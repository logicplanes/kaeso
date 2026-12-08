import { icons, type IconData } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { desktopShell } from "./desktop";

export interface SettingsPage {
  id: string;
  label: () => string;
  icon: IconData;
  path: string;
  right?: string;
  appOnly?: boolean;
}

export const ACCOUNT_PAGES: SettingsPage[] = [
  { id: "profile", label: () => t("shell.settings.profile", "Profile"), icon: icons.member, path: "profile" },
  { id: "security", label: () => t("shell.settings.security", "Security"), icon: icons.security, path: "security" },
  { id: "sessions", label: () => t("shell.settings.sessions", "Sessions"), icon: icons.session, path: "sessions" },
  { id: "keys", label: () => t("shell.page.apiKeys", "API keys"), icon: icons.key, path: "keys" },
  { id: "agents", label: () => t("shell.settings.agents", "Agents"), icon: icons.agent, path: "agents" },
  { id: "connections", label: () => t("shell.settings.connections", "Connections"), icon: icons.provider, path: "connections" },
  { id: "memberships", label: () => t("shell.settings.memberships", "Memberships"), icon: icons.organization, path: "memberships" },
  { id: "notifications", label: () => t("shell.settings.notifications", "Notifications"), icon: icons.notification, path: "notifications" },
  { id: "appearance", label: () => t("shell.settings.appearance", "Appearance"), icon: icons.themeSystem, path: "appearance" },
  { id: "desktop", label: () => t("shell.settings.desktop", "Desktop"), icon: icons.update, path: "desktop", appOnly: true },
];
export const accountPages = () => ACCOUNT_PAGES.filter((p) => !p.appOnly || desktopShell() !== undefined);
export const ORG_SETTINGS_PAGES: SettingsPage[] = [
  { id: "general", label: () => t("shell.settings.general", "General"), icon: icons.settings, path: "general", right: "org.view" },
  { id: "members", label: () => t("common.members", "Members"), icon: icons.members, path: "members", right: "members.view" },
  { id: "security", label: () => t("shell.settings.security", "Security"), icon: icons.security, path: "security", right: "org.view" },
  { id: "guardrails", label: () => t("shell.settings.guardrails", "Guardrails"), icon: icons.guardrail, path: "guardrails", right: "guardrails.view" },
  { id: "limits", label: () => t("shell.settings.limits", "Limits"), icon: icons.limit, path: "limits", right: "org.limits.view" },
  { id: "platform-keys", label: () => t("shell.settings.platformKeys", "Platform keys"), icon: icons.key, path: "platform-keys", right: "platform_keys.view" },
  { id: "webhooks", label: () => t("shell.settings.webhooks", "Webhooks"), icon: icons.api, path: "webhooks", right: "webhooks.view" },
  { id: "shared-links", label: () => t("shell.settings.sharedLinks", "Shared links"), icon: icons.alias, path: "shared-links", right: "usage.share" },
  { id: "logging", label: () => t("shell.settings.logging", "Logging"), icon: icons.requestLog, path: "logging", right: "org.view" },
  { id: "audit-log", label: () => t("shell.page.auditLog", "Audit log"), icon: icons.audit, path: "audit-log", right: "audit_log.view" },
];
export const INSTANCE_PAGES: SettingsPage[] = [
  { id: "general", label: () => t("shell.settings.general", "General"), icon: icons.settings, path: "general" },
  { id: "users", label: () => t("shell.settings.users", "Users"), icon: icons.members, path: "users" },
  { id: "orgs", label: () => t("shell.organizations", "Organizations"), icon: icons.organization, path: "orgs" },
  { id: "logging", label: () => t("shell.settings.logging", "Logging"), icon: icons.requestLog, path: "logging" },
  { id: "updates", label: () => t("shell.settings.updates", "Updates"), icon: icons.update, path: "updates" },
  { id: "system", label: () => t("shell.settings.system", "System"), icon: icons.instance, path: "system" },
  { id: "audit-log", label: () => t("shell.page.auditLog", "Audit log"), icon: icons.audit, path: "audit-log" },
];
// Last in the settings, after the instance's pages, for every signed-in person.
export const ABOUT_PAGES: SettingsPage[] = [{ id: "about", label: () => t("shell.settings.about", "About"), icon: icons.info, path: "about" }];
