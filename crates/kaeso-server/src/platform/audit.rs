use kaeso_core::id::{AuditEventId, OrgId, ProjectId, UserId};
use kaeso_store::pg::audit::{self, NewEvent};
use serde::Serialize;
use serde_json::Value;

use super::access::{Caller, Ctx};
use super::error::ApiResult;
use crate::services::notifications::dispatch::{Event as Notice, record};

macro_rules! actions {
    (pub const $list:ident = [$($variant:ident = $name:literal,)*];) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Action {
            $($variant,)*
        }

        impl Action {
            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }
        }

        pub const $list: &[&str] = &[$($name,)*];
    };
}

// Spelled as a constant because the console's test reads the action names from this list.
actions! {
    pub const ACTIONS = [
        AgentAuthorize = "agent.authorize",
        AgentOrgAccessRevoke = "agent.org_access_revoke",
        AgentRevoke = "agent.revoke",
        AgentRightsUpdate = "agent.rights_update",
        AgentUpdate = "agent.update",
        AgentProtectionUpdate = "agent_protection.update",
        AliasCreate = "alias.create",
        AliasDelete = "alias.delete",
        AliasUpdate = "alias.update",
        AuditLogExport = "audit_log.export",
        CatalogueModelCheck = "catalogue_model.check",
        CatalogueModelCreate = "catalogue_model.create",
        CatalogueModelDelete = "catalogue_model.delete",
        CatalogueModelLineMove = "catalogue_model.line_move",
        CatalogueModelLineUpdate = "catalogue_model.line_update",
        CatalogueModelMove = "catalogue_model.move",
        CatalogueModelPriceChange = "catalogue_model.price_change",
        CatalogueModelUpdate = "catalogue_model.update",
        CredentialAssign = "credential.assign",
        CredentialCreate = "credential.create",
        CredentialDefault = "credential.default",
        CredentialDelete = "credential.delete",
        CredentialRename = "credential.rename",
        CredentialReplace = "credential.replace",
        CustomProviderCreate = "custom_provider.create",
        CustomProviderDelete = "custom_provider.delete",
        CustomProviderUpdate = "custom_provider.update",
        DatasetArchive = "dataset.archive",
        DatasetCreate = "dataset.create",
        DatasetExport = "dataset.export",
        DatasetItemDelete = "dataset.item_delete",
        DatasetItemUpdate = "dataset.item_update",
        DatasetItemsAdd = "dataset.items_add",
        DatasetUpdate = "dataset.update",
        EvalCancel = "eval.cancel",
        EvalExport = "eval.export",
        EvalStart = "eval.start",
        GroupCreate = "group.create",
        GroupDelete = "group.delete",
        GroupMemberAdd = "group.member_add",
        GroupMemberRemove = "group.member_remove",
        GroupUpdate = "group.update",
        GuardrailCreate = "guardrail.create",
        GuardrailDelete = "guardrail.delete",
        GuardrailSecretRotate = "guardrail.secret_rotate",
        GuardrailUpdate = "guardrail.update",
        InstanceAdminSsoUpdate = "instance.admin_sso_update",
        InstanceAgentsPolicy = "instance.agents_policy",
        InstanceAnnouncements = "instance.announcements",
        InstanceFeedback = "instance.feedback",
        InstanceFeedbackSent = "instance.feedback_sent",
        InstanceInvite = "instance.invite",
        InstanceInviteLink = "instance.invite_link",
        InstanceInviteResend = "instance.invite_resend",
        InstanceInviteRevoke = "instance.invite_revoke",
        InstanceSettingsUpdate = "instance.settings_update",
        InstanceSetup = "instance.setup",
        InstanceUpdateCheck = "instance.update_check",
        InstanceUpdateFinish = "instance.update_finish",
        InstanceUpdateSettings = "instance.update_settings",
        InstanceUpdateStart = "instance.update_start",
        InstanceUsageReport = "instance.usage_report",
        InviteAccept = "invite.accept",
        InviteCreate = "invite.create",
        InviteLink = "invite.link",
        InviteResend = "invite.resend",
        InviteRevoke = "invite.revoke",
        KeyAllowedNetworks = "key.allowed_networks",
        KeyArchive = "key.archive",
        KeyCreate = "key.create",
        KeyCreateForMember = "key.create_for_member",
        KeyDisable = "key.disable",
        KeyEnable = "key.enable",
        KeyRename = "key.rename",
        KeyRotate = "key.rotate",
        KeyProvisionClaim = "key_provision.claim",
        KeyProvisionCreate = "key_provision.create",
        KeyProvisionRevoke = "key_provision.revoke",
        KpmrModelDelisted = "kpmr.model_delisted",
        KpmrPriceChange = "kpmr.price_change",
        LimitCreate = "limit.create",
        LimitDelete = "limit.delete",
        LimitThresholdReached = "limit.threshold_reached",
        LimitUpdate = "limit.update",
        LogsDelete = "logs.delete",
        LogsExport = "logs.export",
        LogsFeedbackDelete = "logs.feedback_delete",
        LogsFeedbackSet = "logs.feedback_set",
        LogsProjectContentLogging = "logs.project_content_logging",
        LogsProjectKeepMedia = "logs.project_keep_media",
        LogsSettingsUpdate = "logs.settings_update",
        McpServerConnect = "mcp_server.connect",
        McpServerCreate = "mcp_server.create",
        McpServerDelete = "mcp_server.delete",
        McpServerDisconnect = "mcp_server.disconnect",
        McpServerUpdate = "mcp_server.update",
        MemberDeprovision = "member.deprovision",
        MemberJoinBySso = "member.join_by_sso",
        MemberProvision = "member.provision",
        MemberRemove = "member.remove",
        MemberRightsUpdate = "member.rights_update",
        ModelAccessUpdate = "model_access.update",
        ModelTokenArchive = "model_token.archive",
        ModelTokenCreate = "model_token.create",
        ModelTokenUpdate = "model_token.update",
        OrgCreate = "org.create",
        OrgDeleteFinal = "org.delete_final",
        OrgDeleteNow = "org.delete_now",
        OrgOwnerAppointed = "org.owner_appointed",
        OrgOwnerAppointedByInstanceAdmin = "org.owner_appointed_by_instance_admin",
        OrgOwnershipTransfer = "org.ownership_transfer",
        OrgRestore = "org.restore",
        OrgScheduleDeletion = "org.schedule_deletion",
        OrgUpdate = "org.update",
        PlatformKeyAllowedNetworks = "platform_key.allowed_networks",
        PlatformKeyArchive = "platform_key.archive",
        PlatformKeyCreate = "platform_key.create",
        PlatformKeyDisable = "platform_key.disable",
        PlatformKeyEnable = "platform_key.enable",
        PlatformKeyRotate = "platform_key.rotate",
        PortalGrantCreate = "portal_grant.create",
        PortalGrantRevoke = "portal_grant.revoke",
        ProjectAllowedNetworks = "project.allowed_networks",
        ProjectArchive = "project.archive",
        ProjectCreate = "project.create",
        ProjectGuardrailsUpdate = "project.guardrails_update",
        ProjectKeyPolicy = "project.key_policy",
        ProjectMcpServersUpdate = "project.mcp_servers_update",
        ProjectMemberAdd = "project.member_add",
        ProjectMemberRemove = "project.member_remove",
        ProjectMemberRightsUpdate = "project.member_rights_update",
        ProjectModelLifecycle = "project.model_lifecycle",
        ProjectToolsUpdate = "project.tools_update",
        ProjectUpdate = "project.update",
        ProjectPriceCancel = "project_price.cancel",
        ProjectPriceRemove = "project_price.remove",
        ProjectPriceSet = "project_price.set",
        PromptArchive = "prompt.archive",
        PromptCreate = "prompt.create",
        PromptLabelMove = "prompt.label_move",
        PromptLabelRemove = "prompt.label_remove",
        PromptUpdate = "prompt.update",
        PromptVersionCreate = "prompt.version_create",
        ResponseCacheClear = "response_cache.clear",
        ResponseCacheOrgUpdate = "response_cache.org_update",
        ResponseCacheProjectUpdate = "response_cache.project_update",
        RoleCreate = "role.create",
        RoleDelete = "role.delete",
        RoleUpdate = "role.update",
        SearchCapProjectUpdate = "search_cap.project_update",
        SecurityAgentsPolicy = "security.agents_policy",
        SecurityAllowedNetworks = "security.allowed_networks",
        SecurityKeyPolicy = "security.key_policy",
        SecurityRequire2fa = "security.require_2fa",
        SecurityRequireSso = "security.require_sso",
        SecurityScimDelete = "security.scim_delete",
        SecurityScimRotate = "security.scim_rotate",
        SecuritySharedLinks = "security.shared_links",
        SecuritySsoDelete = "security.sso_delete",
        SecuritySsoDomainVerify = "security.sso_domain_verify",
        SecuritySsoGroupsUpdate = "security.sso_groups_update",
        SecuritySsoUpdate = "security.sso_update",
        ServiceAccountArchive = "service_account.archive",
        ServiceAccountCreate = "service_account.create",
        ServiceAccountUpdate = "service_account.update",
        SessionResume = "session.resume",
        SessionStop = "session.stop",
        SharedLinkCopy = "shared_link.copy",
        SharedLinkCreate = "shared_link.create",
        SharedLinkOpen = "shared_link.open",
        SharedLinkRenew = "shared_link.renew",
        SharedLinkRevoke = "shared_link.revoke",
        SharedLinkUpdate = "shared_link.update",
        SourceArchive = "source.archive",
        SourceCreate = "source.create",
        SourceRotate = "source.rotate",
        SourceUpdate = "source.update",
        StoredResponsesOrgUpdate = "stored_responses.org_update",
        StoredResponsesProjectUpdate = "stored_responses.project_update",
        ToolApprove = "tool.approve",
        ToolAutoApprove = "tool.auto_approve",
        ToolReject = "tool.reject",
        ToolAccessUpdate = "tool_access.update",
        UsageCostProjectUpdate = "usage_cost.project_update",
        User2faReset = "user.2fa_reset",
        UserCreateByInvite = "user.create_by_invite",
        UserCreateBySso = "user.create_by_sso",
        UserDeactivate = "user.deactivate",
        UserDelete = "user.delete",
        UserEmailChange = "user.email_change",
        UserEmailChangeCancel = "user.email_change_cancel",
        UserEmailChangeRequest = "user.email_change_request",
        UserInstanceAdmin = "user.instance_admin",
        UserNotifications = "user.notifications",
        UserPasswordChange = "user.password_change",
        UserPasswordLink = "user.password_link",
        UserPasswordReset = "user.password_reset",
        UserReactivate = "user.reactivate",
        UserRecoveryCodesRegenerate = "user.recovery_codes_regenerate",
        UserSessionsRevoke = "user.sessions_revoke",
        UserSignInConfirm = "user.sign_in_confirm",
        UserSignInLink = "user.sign_in_link",
        UserSignup = "user.signup",
        UserSsoLink = "user.sso_link",
        UserSsoUnlink = "user.sso_unlink",
        UserTotpDisable = "user.totp_disable",
        UserTotpEnable = "user.totp_enable",
        UserUpdate = "user.update",
        WebhookCreate = "webhook.create",
        WebhookDelete = "webhook.delete",
        WebhookSecretRotate = "webhook.secret_rotate",
        WebhookUpdate = "webhook.update",
    ];
}

#[derive(Debug)]
#[must_use = "an audit event must be written with `write`"]
pub struct Event<'c> {
    ctx: &'c Ctx,
    org: Option<OrgId>,
    project: Option<ProjectId>,
    action: Action,
    target: Option<(&'static str, String)>,
    before: Option<Value>,
    after: Option<Value>,
    actor: Option<UserId>,
}

impl Ctx {
    pub fn audit(&self, org: Option<OrgId>, action: Action) -> Event<'_> {
        let project = match (&self.project, org) {
            (Some(p), Some(o)) if p.project.org_id == o.uuid() => Some(p.id()),
            _ => None,
        };
        Event {
            ctx: self,
            org,
            project,
            action,
            target: None,
            before: None,
            after: None,
            actor: None,
        }
    }
}

impl Event<'_> {
    pub fn target(mut self, kind: &'static str, id: impl ToString) -> Self {
        self.target = Some((kind, id.to_string()));
        self
    }

    pub fn project(mut self, project: ProjectId) -> Self {
        self.project = Some(project);
        self
    }

    pub fn by(mut self, user: UserId) -> Self {
        self.actor = Some(user);
        self
    }

    pub fn before(mut self, v: impl Serialize) -> Self {
        self.before = snapshot(self.action.as_str(), "before", v);
        self
    }

    pub fn after(mut self, v: impl Serialize) -> Self {
        self.after = snapshot(self.action.as_str(), "after", v);
        self
    }

    pub async fn write(self, db: &mut sqlx::PgConnection) -> ApiResult<()> {
        let agent_id = self.ctx.agent().map(|a| a.agent.id);
        let (actor_kind, actor_id) = match (&self.actor, &self.ctx.caller) {
            (_, Caller::Agent(a)) => ("agent", Some(a.user_id())),
            (Some(user), _) => ("user", Some(user.uuid())),
            (None, Caller::Session(s)) => ("user", Some(s.user_id)),
            (None, Caller::ProjectKey(k)) => ("api_key", Some(k.id)),
            (None, Caller::OrgKey(k)) => ("org_platform_key", Some(k.id)),
            (None, Caller::Anonymous) => ("system", None),
        };
        let notice = notices(self.action).then(|| Notice {
            action: self.action,
            org: self.org.map(|o| o.uuid()),
            project: self.project.map(|p| p.uuid()),
            actor: matches!(actor_kind, "user" | "agent")
                .then_some(actor_id)
                .flatten(),
            target: self.target.as_ref().map(|(_, id)| id.clone()),
            before: self.before.clone(),
            after: self.after.clone(),
        });
        audit::insert(
            db,
            &NewEvent {
                id: AuditEventId::new().uuid(),
                org_id: self.org.map(|o| o.uuid()),
                project_id: self.project.map(|p| p.uuid()),
                actor_kind,
                actor_id,
                agent_id,
                action: self.action.as_str(),
                target_kind: self.target.as_ref().map(|(k, _)| *k),
                target_id: self.target.as_ref().map(|(_, id)| id.as_str()),
                before: self.before,
                after: self.after,
                ip: self.ctx.ip,
                user_agent: self.ctx.user_agent.as_deref(),
                request_id: Some(self.ctx.request_id.uuid()),
                at: self.ctx.now,
            },
        )
        .await?;
        if let Some(n) = notice {
            record(n);
        }
        Ok(())
    }
}

fn notices(action: Action) -> bool {
    !crate::services::notifications::dispatch::kinds(action).is_empty()
}

fn snapshot(action: &'static str, side: &'static str, v: impl Serialize) -> Option<Value> {
    let v = serde_json::to_value(v)
        .inspect_err(|e| {
            tracing::error!(error = %e, action, side, "audit snapshot could not be serialized");
        })
        .ok();
    super::audit_log::mask_address(action, v)
}

pub async fn system(
    db: &mut sqlx::PgConnection,
    org: Option<OrgId>,
    action: Action,
    target: Option<(&'static str, String)>,
    after: Option<Value>,
    at: time::OffsetDateTime,
) -> ApiResult<()> {
    system_change(db, org, action, target, None, after, at).await
}

pub async fn system_change(
    db: &mut sqlx::PgConnection,
    org: Option<OrgId>,
    action: Action,
    target: Option<(&'static str, String)>,
    before: Option<Value>,
    after: Option<Value>,
    at: time::OffsetDateTime,
) -> ApiResult<()> {
    system_event(db, org, action, target, before, after, at).await?;
    Ok(())
}

// For what a person finishes outside the Platform API, such as a sign-in that returns through
// a browser redirect, where there is no request context to take the actor from.
pub async fn user_event(
    db: &mut sqlx::PgConnection,
    org: OrgId,
    user: UserId,
    action: Action,
    target: (&'static str, String),
    after: Option<Value>,
    at: time::OffsetDateTime,
) -> Result<(), kaeso_store::StoreError> {
    let notice = notices(action).then(|| Notice {
        action,
        org: Some(org.uuid()),
        project: None,
        actor: Some(user.uuid()),
        target: Some(target.1.clone()),
        before: None,
        after: after.clone(),
    });
    audit::insert(
        db,
        &NewEvent {
            id: AuditEventId::new().uuid(),
            org_id: Some(org.uuid()),
            project_id: None,
            actor_kind: "user",
            actor_id: Some(user.uuid()),
            agent_id: None,
            action: action.as_str(),
            target_kind: Some(target.0),
            target_id: Some(target.1.as_str()),
            before: None,
            after,
            ip: None,
            user_agent: None,
            request_id: None,
            at,
        },
    )
    .await?;
    if let Some(n) = notice {
        record(n);
    }
    Ok(())
}

pub async fn system_event(
    db: &mut sqlx::PgConnection,
    org: Option<OrgId>,
    action: Action,
    target: Option<(&'static str, String)>,
    before: Option<Value>,
    after: Option<Value>,
    at: time::OffsetDateTime,
) -> Result<(), kaeso_store::StoreError> {
    system_event_in(db, (org, None), action, target, before, after, at).await
}

pub async fn system_project_event(
    db: &mut sqlx::PgConnection,
    (org, project): (OrgId, ProjectId),
    action: Action,
    target: Option<(&'static str, String)>,
    before: Option<Value>,
    after: Option<Value>,
    at: time::OffsetDateTime,
) -> Result<(), kaeso_store::StoreError> {
    system_event_in(
        db,
        (Some(org), Some(project)),
        action,
        target,
        before,
        after,
        at,
    )
    .await
}

async fn system_event_in(
    db: &mut sqlx::PgConnection,
    (org, project): (Option<OrgId>, Option<ProjectId>),
    action: Action,
    target: Option<(&'static str, String)>,
    before: Option<Value>,
    after: Option<Value>,
    at: time::OffsetDateTime,
) -> Result<(), kaeso_store::StoreError> {
    let notice = notices(action).then(|| Notice {
        action,
        org: org.map(|o| o.uuid()),
        project: project.map(|p| p.uuid()),
        actor: None,
        target: target.as_ref().map(|(_, id)| id.clone()),
        before: before.clone(),
        after: after.clone(),
    });
    audit::insert(
        db,
        &NewEvent {
            id: AuditEventId::new().uuid(),
            org_id: org.map(|o| o.uuid()),
            project_id: project.map(|p| p.uuid()),
            actor_kind: "system",
            actor_id: None,
            agent_id: None,
            action: action.as_str(),
            target_kind: target.as_ref().map(|(k, _)| *k),
            target_id: target.as_ref().map(|(_, id)| id.as_str()),
            before,
            after,
            ip: None,
            user_agent: None,
            request_id: None,
            at,
        },
    )
    .await?;
    if let Some(n) = notice {
        record(n);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ACTIONS, snapshot};
    use serde::{Serialize, Serializer};

    struct Unserializable;

    impl Serialize for Unserializable {
        fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("no snapshot"))
        }
    }

    #[test]
    fn actions_are_sorted_and_named_kind_dot_verb() {
        assert!(
            ACTIONS.windows(2).all(|w| w[0] < w[1]),
            "ACTIONS must be sorted and unique"
        );
        for action in ACTIONS {
            let (kind, verb) = action.split_once('.').unwrap_or_default();
            assert!(
                !kind.is_empty() && !verb.is_empty() && !verb.contains('.'),
                "{action}"
            );
        }
    }

    #[test]
    fn snapshots_that_cannot_be_serialized_are_left_out_not_written_as_null() {
        assert_eq!(snapshot("org.update", "before", Unserializable), None);
        assert_eq!(
            snapshot("org.update", "after", serde_json::json!({ "name": "Acme" })),
            Some(serde_json::json!({ "name": "Acme" }))
        );
    }
}
