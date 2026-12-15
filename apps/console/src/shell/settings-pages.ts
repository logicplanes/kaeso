import { icons } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { desktopShell } from "./desktop";
import type { SettingsPage } from "./org-settings-pages";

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
