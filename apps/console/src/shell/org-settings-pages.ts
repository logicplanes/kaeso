import { icons, type IconData } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

export interface SettingsPage {
  id: string;
  label: () => string;
  icon: IconData;
  path: string;
  right?: string;
  appOnly?: boolean;
}

// Apart from the other settings pages: the sidebar's tree lists these on every page, the rest load with the settings.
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
