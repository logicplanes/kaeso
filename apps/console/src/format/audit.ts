import { t } from "~/i18n";
import { joinList } from "./labels";

const KIND_LABELS: Record<string, () => string> = {
  agent: () => t("format.audit.kind.agent", "Agents"),
  agent_protection: () => t("format.audit.kind.agentProtection", "Agent protection"),
  alias: () => t("format.audit.kind.alias", "Aliases"),
  audit_log: () => t("format.audit.kind.auditLog", "Audit log"),
  catalogue_model: () => t("format.audit.kind.catalogueModel", "Models"),
  credential: () => t("format.audit.kind.credential", "Provider keys"),
  custom_provider: () => t("format.audit.kind.customProvider", "Custom providers"),
  group: () => t("format.audit.kind.group", "Groups"),
  guardrail: () => t("format.audit.kind.guardrail", "Guardrails"),
  instance: () => t("format.audit.kind.instance", "Instance"),
  invite: () => t("format.audit.kind.invite", "Invitations"),
  key: () => t("format.audit.kind.key", "Keys"),
  limit: () => t("format.audit.kind.limit", "Limits"),
  logs: () => t("format.audit.kind.logs", "Request logs"),
  mcp_server: () => t("format.audit.kind.mcpServer", "MCP servers"),
  member: () => t("format.audit.kind.member", "Members"),
  kpmr: () => t("format.audit.kind.kpmr", "KPMR"),
  key_provision: () => t("format.audit.kind.keyProvision", "Provisioned keys"),
  model_access: () => t("format.audit.kind.modelAccess", "Model access"),
  model_token: () => t("format.audit.kind.modelToken", "Identity provider tokens"),
  models_dev: () => t("format.audit.kind.modelsDev", "Model data before KPMR"),
  org: () => t("format.audit.kind.org", "Organization"),
  platform_key: () => t("format.audit.kind.platformKey", "Platform keys"),
  portal_grant: () => t("format.audit.kind.portalGrant", "Portal clients"),
  project: () => t("format.audit.kind.project", "Projects"),
  project_price: () => t("format.audit.kind.projectPrice", "Model prices"),
  prompt: () => t("format.audit.kind.prompt", "Prompts"),
  dataset: () => t("format.audit.kind.dataset", "Datasets"),
  eval: () => t("format.audit.kind.eval", "Evals"),
  response_cache: () => t("format.audit.kind.responseCache", "Response cache"),
  role: () => t("format.audit.kind.role", "Roles"),
  security: () => t("format.audit.kind.security", "Security"),
  usage_cost: () => t("format.audit.kind.usageCost", "Cost in replies"),
  search_cap: () => t("format.audit.kind.searchCap", "Search cap"),
  stored_responses: () => t("format.audit.kind.storedResponses", "Stored responses"),
  service_account: () => t("format.audit.kind.serviceAccount", "Service accounts"),
  session: () => t("format.audit.kind.session", "Agent sessions"),
  shared_link: () => t("format.audit.kind.sharedLink", "Shared links"),
  source: () => t("format.audit.kind.source", "Sources"),
  tool: () => t("format.audit.kind.tool", "Tools"),
  tool_access: () => t("format.audit.kind.toolAccess", "Tool access"),
  user: () => t("format.audit.kind.user", "Users"),
  webhook: () => t("format.audit.kind.webhook", "Webhooks"),
};

const ACTION_LABELS: Record<string, () => string> = {
  "alias.create": () => t("format.audit.action.aliasCreate", "Alias created"),
  "alias.update": () => t("format.audit.action.aliasUpdate", "Alias changed"),
  "alias.delete": () => t("format.audit.action.aliasDelete", "Alias deleted"),
  "agent.authorize": () => t("format.audit.action.agentAuthorize", "Agent authorized"),
  "agent.update": () => t("format.audit.action.agentUpdate", "Agent renamed or renewed"),
  "agent.rights_update": () => t("format.audit.action.agentRightsUpdate", "Agent rights changed"),
  "agent.revoke": () => t("format.audit.action.agentRevoke", "Agent revoked"),
  "agent.org_access_revoke": () => t("format.audit.action.agentOrgAccessRevoke", "Organization closed to an agent"),
  "audit_log.export": () => t("format.audit.action.auditLogExport", "Audit log exported"),
  "catalogue_model.create": () => t("format.audit.action.catalogueModelCreate", "Model added"),
  "catalogue_model.update": () => t("format.audit.action.catalogueModelUpdate", "Model values changed"),
  "catalogue_model.line_move": () => t("format.audit.action.catalogueModelLineMove", "Model line moved"),
  "catalogue_model.line_update": () => t("format.audit.action.catalogueModelLineUpdate", "Model line settings changed"),
  "catalogue_model.move": () => t("format.audit.action.catalogueModelMove", "Model moved to its replacement"),
  "catalogue_model.price_change": () => t("format.audit.action.catalogueModelPriceChange", "Model price changed"),
  "catalogue_model.check": () => t("format.audit.action.catalogueModelCheck", "Models checked with the provider"),
  "catalogue_model.delete": () => t("format.audit.action.catalogueModelDelete", "Model removed"),
  "project_price.set": () => t("format.audit.action.projectPriceSet", "Model price set for the project"),
  "project_price.remove": () => t("format.audit.action.projectPriceRemove", "Project price removed"),
  "project_price.cancel": () => t("format.audit.action.projectPriceCancel", "Scheduled project price cancelled"),
  "credential.create": () => t("format.audit.action.credentialCreate", "Provider key added"),
  "credential.replace": () => t("format.audit.action.credentialReplace", "Provider key replaced"),
  "credential.rename": () => t("format.audit.action.credentialRename", "Provider key renamed"),
  "credential.default": () => t("format.audit.action.credentialDefault", "Provider key made the default"),
  "credential.assign": () => t("format.audit.action.credentialAssign", "Provider key assigned to projects"),
  "credential.delete": () => t("format.audit.action.credentialDelete", "Provider key deleted"),
  "custom_provider.create": () => t("format.audit.action.customProviderCreate", "Custom provider added"),
  "custom_provider.update": () => t("format.audit.action.customProviderUpdate", "Custom provider changed"),
  "custom_provider.delete": () => t("format.audit.action.customProviderDelete", "Custom provider deleted"),
  "instance.setup": () => t("format.audit.action.instanceSetup", "Kaeso set up"),
  "instance.invite": () => t("format.audit.action.instanceInvite", "User invited to the install"),
  "instance.invite_link": () => t("format.audit.action.instanceInviteLink", "Link to an invitation to the install printed on the command line"),
  "instance.invite_resend": () => t("format.audit.action.instanceInviteResend", "Invitation to the install sent again"),
  "instance.invite_revoke": () => t("format.audit.action.instanceInviteRevoke", "Invitation to the install revoked"),
  "instance.settings_update": () => t("format.audit.action.instanceSettingsUpdate", "Instance settings changed"),
  "instance.admin_sso_update": () => t("format.audit.action.instanceAdminSsoUpdate", "Single sign-on for instance admins changed"),
  "instance.update_check": () => t("format.audit.action.instanceUpdateCheck", "Checked for updates"),
  "instance.update_settings": () => t("format.audit.action.instanceUpdateSettings", "Update settings changed"),
  "instance.update_start": () => t("format.audit.action.instanceUpdateStart", "Update started"),
  "instance.update_finish": () => t("format.audit.action.instanceUpdateFinish", "Update finished"),
  "instance.usage_report": () => t("format.audit.action.instanceUsageReport", "Usage report agreed to or declined"),
  "instance.announcements": () => t("format.audit.action.instanceAnnouncements", "Announcements from Kaeso turned on or off"),
  "instance.feedback": () => t("format.audit.action.instanceFeedback", "Send feedback turned on or off"),
  "instance.feedback_sent": () => t("format.audit.action.instanceFeedbackSent", "Feedback sent to Kaeso's maintainers"),
  "instance.agents_policy": () => t("format.audit.action.instanceAgentsPolicy", "Instance agent policy changed"),
  "invite.create": () => t("format.audit.action.inviteCreate", "Invitation sent"),
  "invite.link": () => t("format.audit.action.inviteLink", "Invitation link printed on the command line"),
  "invite.resend": () => t("format.audit.action.inviteResend", "Invitation sent again"),
  "invite.revoke": () => t("format.audit.action.inviteRevoke", "Invitation revoked"),
  "invite.accept": () => t("format.audit.action.inviteAccept", "Invitation accepted"),
  "key.create": () => t("format.audit.action.keyCreate", "Key created"),
  "key.create_for_member": () => t("format.audit.action.keyCreateForMember", "Key created for a member"),
  "key_provision.create": () => t("format.audit.action.keyProvisionCreate", "Key provisioned for a member"),
  "key_provision.claim": () => t("format.audit.action.keyProvisionClaim", "Provisioned key claimed"),
  "key_provision.revoke": () => t("format.audit.action.keyProvisionRevoke", "Provisioned key revoked"),
  "key.disable": () => t("format.audit.action.keyDisable", "Key disabled"),
  "key.allowed_networks": () => t("format.audit.action.keyAllowedNetworks", "Key's allowed networks changed"),
  "key.rename": () => t("format.audit.action.keyRename", "Key renamed"),
  "key.enable": () => t("format.audit.action.keyEnable", "Key enabled"),
  "key.archive": () => t("format.audit.action.keyArchive", "Key archived"),
  "key.rotate": () => t("format.audit.action.keyRotate", "Key rotated"),
  "limit.create": () => t("format.audit.action.limitCreate", "Limit added"),
  "limit.update": () => t("format.audit.action.limitUpdate", "Limit changed"),
  "limit.delete": () => t("format.audit.action.limitDelete", "Limit removed"),
  "limit.threshold_reached": () => t("format.audit.action.limitThresholdReached", "Limit alert threshold reached"),
  "logs.settings_update": () => t("format.audit.action.logsSettingsUpdate", "Logging settings changed"),
  "logs.project_content_logging": () => t("format.audit.action.logsProjectContentLogging", "A project's content logging changed"),
  "logs.project_keep_media": () => t("format.audit.action.logsProjectKeepMedia", "A project's kept media changed"),
  "logs.export": () => t("format.audit.action.logsExport", "Request logs exported"),
  "logs.delete": () => t("format.audit.action.logsDelete", "Request logs deleted"),
  "logs.feedback_set": () => t("format.audit.action.logsFeedbackSet", "Request scored"),
  "logs.feedback_delete": () => t("format.audit.action.logsFeedbackDelete", "Request score removed"),
  "group.create": () => t("format.audit.action.groupCreate", "Group added"),
  "group.update": () => t("format.audit.action.groupUpdate", "Group changed"),
  "group.delete": () => t("format.audit.action.groupDelete", "Group deleted"),
  "group.member_add": () => t("format.audit.action.groupMemberAdd", "Added to a group"),
  "group.member_remove": () => t("format.audit.action.groupMemberRemove", "Removed from a group"),
  "guardrail.create": () => t("format.audit.action.guardrailCreate", "Guardrail added"),
  "guardrail.update": () => t("format.audit.action.guardrailUpdate", "Guardrail changed"),
  "guardrail.secret_rotate": () => t("format.audit.action.guardrailSecretRotate", "Guardrail's signing secret replaced"),
  "guardrail.delete": () => t("format.audit.action.guardrailDelete", "Guardrail deleted"),
  "mcp_server.create": () => t("format.audit.action.mcpServerCreate", "MCP server added"),
  "mcp_server.update": () => t("format.audit.action.mcpServerUpdate", "MCP server changed"),
  "mcp_server.connect": () => t("format.audit.action.mcpServerConnect", "Signed in to an MCP server"),
  "mcp_server.delete": () => t("format.audit.action.mcpServerDelete", "MCP server deleted"),
  "mcp_server.disconnect": () => t("format.audit.action.mcpServerDisconnect", "Signed out of an MCP server"),
  "member.rights_update": () => t("format.audit.action.memberRightsUpdate", "Member's role or rights changed"),
  "member.remove": () => t("format.audit.action.memberRemove", "Member removed"),
  "member.join_by_sso": () => t("format.audit.action.memberJoinBySso", "Member joined through single sign-on"),
  "member.provision": () => t("format.audit.action.memberProvision", "Member added by the identity provider"),
  "member.deprovision": () => t("format.audit.action.memberDeprovision", "Member removed by the identity provider"),
  "model_access.update": () => t("format.audit.action.modelAccessUpdate", "Model access changed"),
  "model_token.archive": () => t("format.audit.action.modelTokenArchive", "Token entry archived"),
  "model_token.create": () => t("format.audit.action.modelTokenCreate", "Token entry added"),
  "model_token.update": () => t("format.audit.action.modelTokenUpdate", "Token entry changed"),
  "kpmr.price_change": () => t("format.audit.action.kpmrPriceChange", "Price changed in KPMR"),
  "kpmr.model_delisted": () => t("format.audit.action.kpmrModelDelisted", "Model taken off KPMR"),
  "org.create": () => t("format.audit.action.orgCreate", "Organization created"),
  "org.update": () => t("format.audit.action.orgUpdate", "Organization changed"),
  "org.ownership_transfer": () => t("format.audit.action.orgOwnershipTransfer", "Ownership transferred"),
  "org.owner_appointed": () => t("format.audit.action.orgOwnerAppointed", "Owner added"),
  "org.owner_appointed_by_instance_admin": () => t("format.audit.action.orgOwnerAppointedByInstanceAdmin", "Owner added by an instance admin"),
  "org.schedule_deletion": () => t("format.audit.action.orgScheduleDeletion", "Deletion scheduled"),
  "org.restore": () => t("format.audit.action.orgRestore", "Organization restored"),
  "org.delete_now": () => t("format.audit.action.orgDeleteNow", "Organization deleted at once"),
  "org.delete_final": () => t("format.audit.action.orgDeleteFinal", "Organization deleted"),
  "platform_key.create": () => t("format.audit.action.platformKeyCreate", "Platform key created"),
  "platform_key.allowed_networks": () => t("format.audit.action.platformKeyAllowedNetworks", "Platform key's allowed networks changed"),
  "platform_key.disable": () => t("format.audit.action.platformKeyDisable", "Platform key disabled"),
  "platform_key.enable": () => t("format.audit.action.platformKeyEnable", "Platform key enabled"),
  "platform_key.archive": () => t("format.audit.action.platformKeyArchive", "Platform key archived"),
  "platform_key.rotate": () => t("format.audit.action.platformKeyRotate", "Platform key rotated"),
  "portal_grant.create": () => t("format.audit.action.portalGrantCreate", "Client connected to the portal"),
  "portal_grant.revoke": () => t("format.audit.action.portalGrantRevoke", "Client disconnected from the portal"),
  "project.create": () => t("format.audit.action.projectCreate", "Project created"),
  "project.update": () => t("format.audit.action.projectUpdate", "Project changed"),
  "project.model_lifecycle": () => t("format.audit.action.projectModelLifecycle", "A project's model retirement settings changed"),
  "project.allowed_networks": () => t("format.audit.action.projectAllowedNetworks", "Project's allowed networks changed"),
  "project.key_policy": () => t("format.audit.action.projectKeyPolicy", "Project's key lifetime changed"),
  "response_cache.org_update": () => t("format.audit.action.responseCacheOrgUpdate", "Response cache allowed or forbidden"),
  "response_cache.project_update": () => t("format.audit.action.responseCacheProjectUpdate", "A project's response cache changed"),
  "agent_protection.update": () => t("format.audit.action.agentProtectionUpdate", "A project's agent protection changed"),
  "stored_responses.org_update": () => t("format.audit.action.storedResponsesOrgUpdate", "Stored responses allowed or forbidden"),
  "usage_cost.project_update": () => t("format.audit.action.usageCostProjectUpdate", "A project's cost in replies turned on or off"),
  "search_cap.project_update": () => t("format.audit.action.searchCapProjectUpdate", "A project's search cap changed"),
  "stored_responses.project_update": () => t("format.audit.action.storedResponsesProjectUpdate", "A project's stored responses changed"),
  "response_cache.clear": () => t("format.audit.action.responseCacheClear", "A project's response cache cleared"),
  "project.archive": () => t("format.audit.action.projectArchive", "Project archived"),
  "project.member_add": () => t("format.audit.action.projectMemberAdd", "Project member added"),
  "project.member_rights_update": () => t("format.audit.action.projectMemberRightsUpdate", "Project member's role or rights changed"),
  "project.member_remove": () => t("format.audit.action.projectMemberRemove", "Project member removed"),
  "project.mcp_servers_update": () => t("format.audit.action.projectMcpServersUpdate", "Project's MCP servers changed"),
  "project.guardrails_update": () => t("format.audit.action.projectGuardrailsUpdate", "Project's guardrails changed"),
  "project.tools_update": () => t("format.audit.action.projectToolsUpdate", "Project's tools turned on or off"),
  "role.create": () => t("format.audit.action.roleCreate", "Role created"),
  "role.update": () => t("format.audit.action.roleUpdate", "Role changed"),
  "role.delete": () => t("format.audit.action.roleDelete", "Role deleted"),
  "security.sso_update": () => t("format.audit.action.securitySsoUpdate", "Single sign-on set up or changed"),
  "security.sso_groups_update": () => t("format.audit.action.securitySsoGroupsUpdate", "Single sign-on group rules changed"),
  "security.sso_delete": () => t("format.audit.action.securitySsoDelete", "Single sign-on disconnected"),
  "security.sso_domain_verify": () => t("format.audit.action.securitySsoDomainVerify", "Email domain verified"),
  "security.require_sso": () => t("format.audit.action.securityRequireSso", "Single sign-on requirement changed"),
  "security.scim_rotate": () => t("format.audit.action.securityScimRotate", "SCIM token created or replaced"),
  "security.scim_delete": () => t("format.audit.action.securityScimDelete", "SCIM token deleted"),
  "security.require_2fa": () => t("format.audit.action.securityRequire2fa", "Two-factor requirement changed"),
  "security.allowed_networks": () => t("format.audit.action.securityAllowedNetworks", "Allowed networks changed"),
  "security.key_policy": () => t("format.audit.action.securityKeyPolicy", "Key lifetime changed"),
  "security.agents_policy": () => t("format.audit.action.securityAgentsPolicy", "Organization agent policy changed"),
  "security.shared_links": () => t("format.audit.action.securitySharedLinks", "Shared links policy changed"),
  "shared_link.copy": () => t("format.audit.action.sharedLinkCopy", "Shared link copied again"),
  "shared_link.create": () => t("format.audit.action.sharedLinkCreate", "Link shared"),
  "shared_link.open": () => t("format.audit.action.sharedLinkOpen", "Shared link opened"),
  "shared_link.renew": () => t("format.audit.action.sharedLinkRenew", "Shared link given a new address"),
  "shared_link.revoke": () => t("format.audit.action.sharedLinkRevoke", "Shared link revoked"),
  "shared_link.update": () => t("format.audit.action.sharedLinkUpdate", "Shared link changed"),
  "prompt.archive": () => t("format.audit.action.promptArchive", "Prompt archived"),
  "prompt.create": () => t("format.audit.action.promptCreate", "Prompt added"),
  "prompt.label_move": () => t("format.audit.action.promptLabelMove", "Prompt label moved"),
  "prompt.label_remove": () => t("format.audit.action.promptLabelRemove", "Prompt label removed"),
  "prompt.update": () => t("format.audit.action.promptUpdate", "Prompt description changed"),
  "prompt.version_create": () => t("format.audit.action.promptVersionCreate", "Prompt version added"),
  "dataset.archive": () => t("format.audit.action.datasetArchive", "Dataset archived"),
  "dataset.create": () => t("format.audit.action.datasetCreate", "Dataset added"),
  "dataset.export": () => t("format.audit.action.datasetExport", "Dataset exported"),
  "dataset.item_delete": () => t("format.audit.action.datasetItemDelete", "Dataset item removed"),
  "dataset.item_update": () => t("format.audit.action.datasetItemUpdate", "Dataset item changed"),
  "dataset.items_add": () => t("format.audit.action.datasetItemsAdd", "Dataset items added"),
  "dataset.update": () => t("format.audit.action.datasetUpdate", "Dataset renamed or described"),
  "eval.cancel": () => t("format.audit.action.evalCancel", "Eval cancelled"),
  "eval.export": () => t("format.audit.action.evalExport", "Eval results exported"),
  "eval.start": () => t("format.audit.action.evalStart", "Eval started"),
  "source.archive": () => t("format.audit.action.sourceArchive", "Source archived"),
  "source.create": () => t("format.audit.action.sourceCreate", "Source added"),
  "source.rotate": () => t("format.audit.action.sourceRotate", "Source key replaced"),
  "source.update": () => t("format.audit.action.sourceUpdate", "Source changed"),
  "service_account.create": () => t("format.audit.action.serviceAccountCreate", "Service account created"),
  "service_account.update": () => t("format.audit.action.serviceAccountUpdate", "Service account changed"),
  "session.stop": () => t("format.audit.action.sessionStop", "Agent session stopped"),
  "session.resume": () => t("format.audit.action.sessionResume", "Agent session resumed"),
  "service_account.archive": () => t("format.audit.action.serviceAccountArchive", "Service account archived"),
  "tool.approve": () => t("format.audit.action.toolApprove", "Changed tool approved"),
  "tool.auto_approve": () => t("format.audit.action.toolAutoApprove", "Changed tool auto-approved"),
  "tool.reject": () => t("format.audit.action.toolReject", "Changed tool kept off"),
  "tool_access.update": () => t("format.audit.action.toolAccessUpdate", "Tool access changed"),
  "user.signup": () => t("format.audit.action.userSignup", "Account created by sign-up"),
  "user.create_by_invite": () => t("format.audit.action.userCreateByInvite", "Account created from an invitation"),
  "user.create_by_sso": () => t("format.audit.action.userCreateBySso", "Account created by single sign-on"),
  "user.update": () => t("format.audit.action.userUpdate", "Profile changed"),
  "webhook.create": () => t("format.audit.action.webhookCreate", "Webhook added"),
  "webhook.update": () => t("format.audit.action.webhookUpdate", "Webhook changed"),
  "webhook.secret_rotate": () => t("format.audit.action.webhookSecretRotate", "Webhook secret rotated"),
  "webhook.delete": () => t("format.audit.action.webhookDelete", "Webhook deleted"),
  "user.email_change_request": () => t("format.audit.action.userEmailChangeRequest", "Email change requested"),
  "user.email_change_cancel": () => t("format.audit.action.userEmailChangeCancel", "Email change canceled"),
  "user.email_change": () => t("format.audit.action.userEmailChange", "Email address changed"),
  "user.password_change": () => t("format.audit.action.userPasswordChange", "Password changed"),
  "user.password_link": () => t("format.audit.action.userPasswordLink", "Password link printed on the command line"),
  "user.password_reset": () => t("format.audit.action.userPasswordReset", "Password reset"),
  "user.totp_enable": () => t("format.audit.action.userTotpEnable", "Two-factor authentication turned on"),
  "user.totp_disable": () => t("format.audit.action.userTotpDisable", "Two-factor authentication turned off"),
  "user.recovery_codes_regenerate": () => t("format.audit.action.userRecoveryCodesRegenerate", "Recovery codes regenerated"),
  "user.2fa_reset": () => t("format.audit.action.user2faReset", "Two-factor authentication reset"),
  "user.sign_in_confirm": () => t("format.audit.action.userSignInConfirm", "Confirmed the sign-in through single sign-on"),
  "user.sign_in_link": () => t("format.audit.action.userSignInLink", "Sign-in link printed on the command line"),
  "user.sso_link": () => t("format.audit.action.userSsoLink", "Linked to single sign-on"),
  "user.sso_unlink": () => t("format.audit.action.userSsoUnlink", "Unlinked from single sign-on"),
  "user.sessions_revoke": () => t("format.audit.action.userSessionsRevoke", "Sessions ended"),
  "user.notifications": () => t("format.audit.action.userNotifications", "Notification settings changed"),
  "user.deactivate": () => t("format.audit.action.userDeactivate", "User deactivated"),
  "user.reactivate": () => t("format.audit.action.userReactivate", "User reactivated"),
  "user.instance_admin": () => t("format.audit.action.userInstanceAdmin", "Instance admin rights changed"),
  "user.delete": () => t("format.audit.action.userDelete", "User deleted"),
};

export const AUDIT_ACTIONS: Record<string, string[]> = Object.keys(ACTION_LABELS).reduce<Record<string, string[]>>((kinds, action) => {
  const kind = action.slice(0, action.indexOf("."));
  (kinds[kind] ??= []).push(action);
  return kinds;
}, {});

// Actions older gateways wrote, for model data before KPMR and for the default project; the audit log keeps them as they are.
const RETIRED_ACTION_LABELS: Record<string, () => string> = {
  "models_dev.sync": () => t("format.audit.action.modelsDevSync", "Model data synced"),
  "models_dev.price_change": () => t("format.audit.action.modelsDevPriceChange", "Price changed in the model data"),
  "models_dev.model_delisted": () => t("format.audit.action.modelsDevModelDelisted", "Model no longer in the model data"),
  "project.default": () => t("format.audit.action.projectDefault", "Default project changed"),
};

export const auditActionLabel = (action: string): string => (ACTION_LABELS[action] ?? RETIRED_ACTION_LABELS[action])?.() ?? action;

const RETIRED_ACTIONS: Record<string, string[]> = { models_dev: Object.keys(RETIRED_ACTION_LABELS).filter((a) => a.startsWith("models_dev.")) };

export function auditActionOptions(): { value: string; label: string; description: string }[] {
  return [...Object.entries(AUDIT_ACTIONS), ...Object.entries(RETIRED_ACTIONS)].flatMap(([kind, actions]) => [
    {
      value: `${kind}.`,
      label: t("format.audit.everyActionOf", "{kind}: every action", { kind: (KIND_LABELS[kind] as () => string)() }),
      description: `${kind}.*`,
    },
    ...actions.map((a) => ({ value: a, label: auditActionLabel(a), description: a })),
  ]);
}

const TARGET_KINDS: Record<string, () => string> = {
  agent: () => t("format.targetKind.agent", "Agent"),
  user: () => t("format.targetKind.user", "User"),
  org: () => t("common.organization", "Organization"),
  invite: () => t("format.targetKind.invite", "Invitation"),
  project: () => t("common.project", "Project"),
  key_provision: () => t("format.targetKind.keyProvision", "Provisioned key"),
  service_account: () => t("format.targetKind.serviceAccount", "Service account"),
  limit: () => t("format.targetKind.limit", "Limit"),
  credential: () => t("format.targetKind.credential", "Provider key"),
  custom_provider: () => t("format.targetKind.customProvider", "Custom provider"),
  mcp_server: () => t("format.targetKind.mcpServer", "MCP server"),
  group: () => t("format.targetKind.group", "Group"),
  guardrail: () => t("format.targetKind.guardrail", "Guardrail"),
  tool: () => t("format.targetKind.tool", "Tool"),
  portal_grant: () => t("format.targetKind.portalGrant", "Portal client"),
  catalogue_model: () => t("common.model", "Model"),
  project_price: () => t("format.targetKind.projectPrice", "Model price"),
  alias: () => t("format.targetKind.alias", "Alias"),
  platform_key: () => t("format.targetKind.platformKey", "Platform key"),
  key: () => t("format.targetKind.key", "Key"),
  role: () => t("format.targetKind.role", "Role"),
  update: () => t("format.targetKind.update", "Update"),
  webhook: () => t("format.targetKind.webhook", "Webhook"),
  shared_link: () => t("format.targetKind.sharedLink", "Shared link"),
  source: () => t("format.targetKind.source", "Source"),
  prompt: () => t("format.targetKind.prompt", "Prompt"),
  dataset: () => t("format.targetKind.dataset", "Dataset"),
  eval: () => t("format.targetKind.eval", "Eval"),
};
export const targetKindLabel = (kind: string) => TARGET_KINDS[kind]?.() ?? kind;

type Json = Record<string, unknown> | null | undefined;
const list = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : []);
const obj = (v: unknown): Json => (v && typeof v === "object" && !Array.isArray(v) ? (v as Record<string, unknown>) : null);

export function rightsChangeSummary(before: unknown, after: unknown, name: (right: string) => string): string | null {
  const b = obj(before);
  const a = obj(after);
  const parts: string[] = [];
  for (const key of ["rights", "project_rights"] as const) {
    const was = new Set(list(b?.[key]));
    const now = new Set(list(a?.[key]));
    const added = [...now].filter((r) => !was.has(r)).map((r) => `+ ${name(r)}`);
    const removed = [...was].filter((r) => !now.has(r)).map((r) => `− ${name(r)}`);
    if (!added.length && !removed.length) continue;
    const changes = joinList([...added, ...removed]);
    parts.push(key === "rights" ? changes : t("format.audit.everyProject", "in every project {changes}", { changes }));
  }
  const roleOf = (j: Json) => {
    const role = obj(j?.["role"]);
    return typeof role?.["name"] === "string"
      ? role["name"]
      : typeof j?.["name"] === "string"
        ? j["name"]
        : typeof j?.["preset"] === "string"
          ? j["preset"]
          : null;
  };
  const was = roleOf(b);
  const now = roleOf(a);
  const lead = was && now && was !== now ? `${was} → ${now}` : (now ?? was);
  if (!parts.length) return was && now && was !== now ? lead : null;
  const changes = parts.join(t("format.audit.partSeparator", "; "));
  return lead ? t("format.audit.roleRights", "{role}: {changes}", { role: lead, changes }) : changes;
}

const text = (v: unknown): string | null => (typeof v === "string" && v ? v : null);

export function snapshotName(e: { target_kind?: string | null; before?: unknown; after?: unknown }): string | null {
  for (const side of [obj(e.after), obj(e.before)]) {
    if (!side) continue;
    const name =
      e.target_kind === "catalogue_model"
        ? text(side["provider"]) && text(side["model_id"])
          ? `${text(side["provider"])}/${text(side["model_id"])}`
          : text(side["model_id"])
        : e.target_kind === "invite"
          ? text(side["email"])
          : e.target_kind === "limit"
            ? text(side["description"])
            : e.target_kind === "org"
              ? (text(obj(side["org"])?.["name"]) ?? text(side["name"]))
              : e.target_kind === "tool"
                ? text(obj(side["definition"])?.["name"])
                : e.target_kind === "prompt"
                  ? (text(obj(side["prompt"])?.["name"]) ?? text(side["name"]))
                  : e.target_kind === "project_price"
                    ? [text(side["provider"]), text(side["model_id"])].filter(Boolean).join("/")
                    : e.target_kind === "shared_link"
                      ? text(side["title"])
                      : (text(side["name"]) ?? (e.target_kind === "user" ? text(side["email"]) : null));
    if (name) return name;
  }
  return null;
}
