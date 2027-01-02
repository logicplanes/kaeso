use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use kaeso_core::id::{OrgId, SessionId, UserId};
use kaeso_core::rights::OrgHolding;
use kaeso_store::pg::{members, sessions as store, totp, users};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::auth::sessions::{self, IDLE_LIFETIME};
use crate::platform::access::{Area, Ctx, PolicyGap, policy_gap};
use crate::platform::audit::Action;
use crate::platform::cookies;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::grants::{RoleRef, org_from_store};
use crate::platform::orgs::platform_keys;
use crate::platform::params::Path;
use crate::platform::views::{ManagedBy, SessionView, UserView};
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "One org the user belongs to.")]
pub struct Membership {
    #[doc = "The org."]
    pub org_id: OrgId,
    #[doc = "The org's name."]
    #[schema(example = "Acme")]
    pub org_name: String,
    #[doc = "`active` or `scheduled_for_deletion`; a scheduled org is read-only."]
    pub org_state: String,
    #[doc = "When a scheduled deletion becomes final; `null` while active."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub org_deletion_due_at: Option<OffsetDateTime>,
    #[doc = "The org's picture; `null` without one."]
    pub org_avatar_url: Option<String>,
    #[doc = "The user's org role."]
    pub role: RoleRef,
    #[doc = "Deprecated: the built-in role's name (`owner`, `admin`, `billing`,\n\
        `developer`, `auditor`, `member`); `null` for a custom role. Removed in 0.13.0."]
    #[schema(example = "owner", deprecated)]
    pub preset: Option<String>,
    #[doc = "The user's effective org rights. In an org scheduled for deletion,\n\
        which is read-only, only the rights to see and export, and\n\
        `org.delete`, which restores it."]
    pub rights: Vec<&'static str>,
    #[doc = "The project rights the user's org role holds in every project of the\n\
        org (all of them for owners and admins), read-only ones only while\n\
        the org is scheduled for deletion. Their rights in one project:\n\
        `orgs/{org}/projects/{project}/my-rights`."]
    pub project_rights: Vec<&'static str>,
    #[doc = "Whether the user holds what creating, rotating and setting the allowed\n\
        networks of the org's platform keys need beyond those endpoints' own\n\
        rights: a platform key acts with the Admin role's rights, so every org\n\
        and every-project right of the built-in Admin role, whatever role grants\n\
        them. Only from a console session; `false` while the org is scheduled\n\
        for deletion."]
    pub can_mint_platform_keys: bool,
    #[doc = "Whether this session may use the org: `ok`, `needs_2fa` (set up TOTP\n\
        and sign in with it), `needs_sso` (the org manages the account and\n\
        requires SSO; sign in through its identity provider) or\n\
        `needs_other_sign_in` (this session came from the SSO of an org that\n\
        doesn't manage the account; sign in with a password or a sign-in link)."]
    #[schema(example = "ok")]
    pub access: &'static str,
    #[doc = "Whether the org has an SSO connection, so it manages the accounts at its\n\
        verified email domains and its other members are guests."]
    pub sso: bool,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "Who is signed in.")]
pub struct WhoAmI {
    #[doc = "The user."]
    pub user: UserView,
    #[doc = "Whether the user has confirmed TOTP."]
    pub totp_enabled: bool,
    #[doc = "This session."]
    pub session: SessionView,
    #[doc = "The org that manages the account: its address is at a verified email\n\
        domain of an org with an SSO connection. A sign-in through that org's\n\
        SSO counts like a password one; for `instance/*`, only when an instance\n\
        admin chose that org for instance admins. `null` for\n\
        an account no org manages."]
    pub managed_by: Option<ManagedBy>,
    #[doc = "The user's orgs."]
    pub memberships: Vec<Membership>,
    #[doc = "Whether the user may create organizations (`POST me/orgs`): always\n\
        for instance admins; for everyone else as the instance setting\n\
        `org_creation` says, by their email domain when it is\n\
        `allowed_domains`. Never from a session that came from the SSO of an\n\
        org that doesn't manage the account."]
    pub can_create_orgs: bool,
    #[doc = "Whether this session may use `instance/*`: the user is an instance\n\
        admin and didn't sign in through an org's SSO, or signed in through\n\
        the SSO of the org chosen for instance admins, which manages the\n\
        account."]
    pub can_administer_instance: bool,
    #[doc = "Whether orgs can be deleted on this instance, and how long a deletion\n\
        waits."]
    pub org_deletion: OrgDeletionPolicy,
    #[doc = "The language the console is shown in, as in `me`:\n\
        the console reads it at start, before anything else is shown."]
    pub locale: crate::platform::me::profile::UserLocale,
    #[doc = "The install's IANA time zone: the console shows every time in it."]
    #[schema(example = "Europe/Berlin")]
    pub timezone: String,
    #[doc = "Whether the install keeps request logs. When `false`, the logs\n\
        endpoints answer `404` and usage is still counted."]
    pub request_logs: bool,
    #[doc = "The origin apps reach the model API at when it has a hostname of its own\n\
        (`api_url`); `null` when that is the address of this install."]
    #[schema(example = "https://llm.example.com")]
    pub api_url: Option<String>,
    #[doc = "Whether the install is a public, read-only demo (`auth.demo_user`):\n\
        every visitor is its demo user, and every change is refused."]
    pub demo: bool,
    #[doc = "The operator's legal pages, which the console links (`legal.*`)."]
    pub legal: super::methods::LegalLinksView,
    #[doc = "Whether the console asks this instance admin about the anonymous\n\
        usage report: the configuration leaves it to instance admins and none\n\
        answered for the report's current schema (`instance/usage-report`).\n\
        `false` until a first request went through.\n\
        Always `false` for everyone else."]
    pub usage_report_notice: bool,
    #[doc = "Whether the console's account menu offers Send feedback (`me/feedback`):\n\
        on unless the install, its instance admins, the usage report or update\n\
        checks turn it off."]
    pub feedback: bool,
    #[doc = "Whether Kaeso's maintainers announce something this user hasn't seen\n\
        (`me/announcements`): the console shows it once, when it is opened."]
    pub announcements: bool,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The instance's org deletion settings, as members see them.")]
pub struct OrgDeletionPolicy {
    #[doc = "Whether an org can be deleted at all."]
    pub allowed: bool,
    #[doc = "Days a deleted org stays read-only and restorable."]
    #[schema(example = 7)]
    pub grace_days: i32,
}

#[utoipa::path(
    get,
    path = "/auth/session",
    summary = "The signed-in user, this session, and the user's orgs with what this\n\
    session may do in each.",
    tag = "auth",
    responses((status = 200, body = WhoAmI))
)]
pub async fn current(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<WhoAmI>> {
    let session = ctx.session()?;
    let user = users::get(&state.pg, session.user_id)
        .await?
        .ok_or_else(|| ApiError::not_found("user"))?;
    let manager = match user.email.as_deref() {
        Some(email) => crate::services::managed::of_address(&state.pg, email).await?,
        None => None,
    };
    let managed = manager.as_ref().map(|m| m.org_id);
    let orgs = members::orgs_of_user(&state.pg, session.user_id).await?;
    let ids: Vec<uuid::Uuid> = orgs.iter().map(|m| m.org_id).collect();
    let connected = kaeso_store::pg::oidc::connected_among(&state.pg, &ids).await?;
    let memberships = orgs
        .into_iter()
        .map(|m| {
            let stored = m.grant();
            let grant = org_from_store(&stored)?;
            let area = Area::Org {
                id: m.org_id,
                require_sso: m.require_sso,
                require_2fa: m.require_2fa,
            };
            let access = match policy_gap(session, managed, area) {
                Some(PolicyGap::NeedsSso) => "needs_sso",
                Some(PolicyGap::NeedsOtherSignIn) => "needs_other_sign_in",
                Some(PolicyGap::Needs2fa) => "needs_2fa",
                None => "ok",
            };
            let mut rights = grant.effective().names();
            let mut project_rights = grant.every_project().names();
            let scheduled = m.org_state == "scheduled_for_deletion";
            let can_mint_platform_keys =
                !scheduled && platform_keys::mints_with(&OrgHolding::of(&grant)).is_ok();
            if scheduled {
                rights.retain(|r| {
                    r.contains(".view") || r.ends_with(".export") || *r == "org.delete"
                });
                project_rights.retain(|r| r.contains(".view") || r.ends_with(".export"));
            }
            Ok(Membership {
                sso: connected.contains(&m.org_id),
                org_id: OrgId::from_uuid(m.org_id),
                org_name: m.org_name,
                org_avatar_url: crate::platform::views::avatar_url(m.org_avatar.as_deref()),
                org_state: m.org_state,
                org_deletion_due_at: m.org_deletion_due_at,
                role: RoleRef::of_org(&stored),
                preset: grant.preset_role().map(|p| p.as_str().to_owned()),
                rights,
                project_rights,
                can_mint_platform_keys,
                access,
            })
        })
        .collect::<ApiResult<Vec<_>>>()?;
    let instance = kaeso_store::pg::instance::get(&state.pg).await?;
    let admin_sso = kaeso_store::pg::instance::admin_sso_org(&state.pg).await?;
    let can_administer_instance = session.is_instance_admin
        && policy_gap(session, managed, Area::Instance { admin_sso }).is_none();
    let usage_report_notice =
        can_administer_instance && crate::services::usage_report::asks(&state).await?;
    let announcements = crate::services::announcements::any_unseen(&state, session.user_id).await?;
    Ok(Json(WhoAmI {
        org_deletion: OrgDeletionPolicy {
            allowed: instance.org_deletion,
            grace_days: instance.org_deletion_grace_days,
        },
        user: UserView::from_row(&user),
        totp_enabled: totp::is_enabled(&state.pg, user.id).await?,
        session: SessionView {
            id: SessionId::from_uuid(session.id),
            method: session.method.clone(),
            second_factor: session.second_factor,
            sso_org: session.oidc_org_id.map(OrgId::from_uuid),
            signed_in_at: session.signed_in_at,
            last_used_at: session.last_used_at,
            expires_at: session.expires_at,
        },
        memberships,
        can_create_orgs: policy_gap(session, managed, Area::Account).is_none()
            && crate::services::accounts::policy(&instance)
                .may_create_orgs(session.is_instance_admin, user.email.as_deref()),
        can_administer_instance,
        managed_by: manager.map(|m| ManagedBy::new(m.org_id, m.org_name)),
        locale: crate::platform::me::profile::UserLocale::from_stored(
            users::get_locale(&state.pg, user.id).await?.as_deref(),
        ),
        timezone: instance.timezone,
        request_logs: state.request_logs(),
        api_url: state.config.own_api_origin(),
        demo: state.config.auth.demo_user().is_some(),
        legal: super::methods::LegalLinksView::of(&state),
        usage_report_notice,
        feedback: crate::services::kaeso_feedback::offered(&state).await?,
        announcements,
    }))
}

#[utoipa::path(
    post,
    path = "/auth/logout",
    summary = "Ends this session and clears the cookie.",
    description = "The next single sign-on in this browser asks the identity provider to sign \
    the person in again instead of reusing its session.",
    tag = "auth",
    responses((status = 204, description = "Signed out."))
)]
pub async fn logout(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Response> {
    let session = ctx.session()?;
    sessions::revoke(
        &state,
        UserId::from_uuid(session.user_id),
        SessionId::from_uuid(session.id),
    )
    .await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    cookies::end_session(&state, response.headers_mut(), ctx.now);
    Ok(response)
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A session in the user's list.")]
pub struct SessionListItem {
    #[doc = "The session."]
    #[serde(flatten)]
    pub session: SessionView,
    #[doc = "When it was created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "The address it signed in from."]
    #[schema(example = "203.0.113.7")]
    pub ip: Option<String>,
    #[doc = "The browser it signed in with."]
    pub user_agent: Option<String>,
    #[doc = "Whether it is the session making this request."]
    pub current: bool,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The user's active sessions.")]
pub struct SessionList {
    #[doc = "Newest first."]
    pub data: Vec<SessionListItem>,
}

#[utoipa::path(
    get,
    path = "/auth/sessions",
    summary = "The signed-in user's active sessions, newest first.",
    description = "On a public demo (`auth.demo_user`), only this session: every visitor is \
    the demo user, and the others' addresses and browsers stay private.",
    tag = "auth",
    responses((status = 200, body = SessionList))
)]
pub async fn list(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<SessionList>> {
    let me = ctx.session()?;
    let only = state.config.auth.demo_user().is_some().then_some(me.id);
    let rows = store::list_for_user(
        &state.pg,
        me.user_id,
        only,
        ctx.now,
        ctx.now - IDLE_LIFETIME,
    )
    .await?;
    Ok(Json(SessionList {
        data: rows
            .into_iter()
            .map(|r| SessionListItem {
                current: r.id == me.id,
                session: SessionView {
                    id: SessionId::from_uuid(r.id),
                    method: r.method,
                    second_factor: r.second_factor,
                    sso_org: r.oidc_org_id.map(OrgId::from_uuid),
                    signed_in_at: r.signed_in_at,
                    last_used_at: r.last_used_at,
                    expires_at: r.expires_at,
                },
                created_at: r.created_at,
                ip: r.ip.map(|n| n.addr().to_string()),
                user_agent: r.user_agent,
            })
            .collect(),
    }))
}

#[utoipa::path(
    delete,
    path = "/auth/sessions/{session}",
    summary = "Ends one of the user's sessions.",
    tag = "auth",
    params(("session" = SessionId, Path, description = "The session to end.")),
    responses((status = 204, description = "Ended."))
)]
pub async fn revoke(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(session): Path<String>,
) -> ApiResult<StatusCode> {
    let user = ctx.user_id()?;
    let id: SessionId = session
        .parse()
        .map_err(|_| ApiError::not_found("session"))?;
    let mut tx = state.pg.begin().await?;
    let hash = store::revoke(&mut *tx, user.uuid(), id.uuid(), ctx.now)
        .await?
        .ok_or_else(|| ApiError::not_found("session"))?;
    ctx.audit(None, Action::UserSessionsRevoke)
        .target("user", user)
        .after(serde_json::json!({ "ended": 1 }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    sessions::forget(&state, &[hash]).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "How many sessions ended.")]
pub struct Revoked {
    #[doc = "The number of sessions ended."]
    pub revoked: usize,
}

#[utoipa::path(
    post,
    path = "/auth/sessions/revoke-all",
    summary = "Ends every session of the user except this one.",
    tag = "auth",
    responses((status = 200, body = Revoked))
)]
pub async fn revoke_all(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<Revoked>> {
    let me = ctx.session()?;
    let user = UserId::from_uuid(me.user_id);
    let mut tx = state.pg.begin().await?;
    let ended =
        sessions::revoke_all_in(&mut tx, user, Some(SessionId::from_uuid(me.id)), ctx.now).await?;
    if !ended.sessions.is_empty() {
        ctx.audit(None, Action::UserSessionsRevoke)
            .target("user", user)
            .after(serde_json::json!({ "ended": ended.sessions.len() }))
            .write(&mut tx)
            .await?;
    }
    tx.commit().await?;
    ended.forget(&state).await;
    Ok(Json(Revoked {
        revoked: ended.sessions.len(),
    }))
}
