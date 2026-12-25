import { icons, type IconData } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import type { LastPlace } from "./last";

export interface OrgAreaPage {
  id: string;
  label: () => string;
  icon: IconData;
  path: string;
  right: string;
  subpages?: true;
}

export const ORG_AREA_PAGES: OrgAreaPage[] = [
  { id: "overview", label: () => t("shell.page.overview", "Overview"), icon: icons.overview, path: "", right: "org.view" },
  { id: "analytics", label: () => t("shell.page.analytics", "Analytics"), icon: icons.usage, path: "analytics", right: "usage.org.view", subpages: true },
  { id: "projects", label: () => t("common.projects", "Projects"), icon: icons.project, path: "projects", right: "org.view" },
  { id: "providers", label: () => t("shell.page.providers", "Providers"), icon: icons.provider, path: "providers", right: "provider_credentials.view" },
  { id: "mcp-servers", label: () => t("shell.page.mcpServers", "MCP servers"), icon: icons.instance, path: "mcp-servers", right: "mcp_servers.view" },
];

/** The settings most used of the organization, its general ones first: where Settings leads, and the icons of a window's tabs. */
export const ORG_ADMINISTRATION_PAGES: OrgAreaPage[] = [
  { id: "general", label: () => t("common.settings", "Settings"), icon: icons.settings, path: "general", right: "org.view" },
  { id: "members", label: () => t("common.members", "Members"), icon: icons.members, path: "members", right: "members.view" },
  { id: "limits", label: () => t("shell.settings.limits", "Limits"), icon: icons.limit, path: "limits", right: "org.limits.view" },
  { id: "audit-log", label: () => t("shell.page.auditLog", "Audit log"), icon: icons.audit, path: "audit-log", right: "audit_log.view" },
];

/**
 * Each page of the organization's settings by its path, with the right that opens it, in the order Settings leads to them.
 * The pages themselves are in `settings-pages.ts`, which the first load leaves out.
 */
export const ORG_SETTINGS_RIGHTS: readonly (readonly [path: string, right: string])[] = [
  ["general", "org.view"],
  ["members", "members.view"],
  ["limits", "org.limits.view"],
  ["audit-log", "audit_log.view"],
  ["guardrails", "guardrails.view"],
  ["platform-keys", "platform_keys.view"],
  ["webhooks", "webhooks.view"],
  ["shared-links", "usage.share"],
];

export const orgPath = (org: string) => `/orgs/${org}`;

export interface ProjectPage {
  id: string;
  label: () => string;
  icon: IconData;
  path: string;
  right: string;
  /** The letter that opens the page after `g`; the shortcuts, the palette, the sidebar and the shortcut sheet all read it. */
  key: string;
  group: ProjectGroup;
}

export type ProjectGroup = "use" | "gateway" | "administration";

export const PROJECT_GROUPS: { id: ProjectGroup; label?: () => string }[] = [
  { id: "use" },
  { id: "gateway", label: () => t("shell.group.gateway", "Gateway") },
  { id: "administration", label: () => t("shell.group.administration", "Administration") },
];

export const PROJECT_PAGES: ProjectPage[] = [
  {
    id: "overview",
    label: () => t("shell.page.overview", "Overview"),
    icon: icons.overview,
    path: "",
    right: "usage.view",
    key: "o",
    group: "use",
  },
  {
    id: "analytics",
    label: () => t("shell.page.analytics", "Analytics"),
    icon: icons.usage,
    path: "analytics",
    right: "usage.view",
    key: "u",
    group: "use",
  },
  {
    id: "logs",
    label: () => t("shell.page.requestLogs", "Request logs"),
    icon: icons.requestLog,
    path: "logs",
    right: "logs.metadata.view",
    key: "l",
    group: "use",
  },
  {
    id: "playground",
    label: () => t("shell.page.playground", "Playground"),
    icon: icons.code,
    path: "playground",
    right: "playground.use",
    key: "y",
    group: "use",
  },
  // Datasets are a tab of Evals, so the entry shows to whoever may see datasets; the runs tab needs `evals.view` too.
  { id: "evals", label: () => t("shell.page.evals", "Evals"), icon: icons.success, path: "evals", right: "datasets.view", key: "j", group: "use" },
  { id: "keys", label: () => t("shell.page.apiKeys", "API keys"), icon: icons.key, path: "keys", right: "keys.all.view", key: "k", group: "gateway" },
  { id: "models", label: () => t("common.models", "Models"), icon: icons.model, path: "models", right: "models.view", key: "m", group: "gateway" },
  { id: "prompts", label: () => t("shell.page.prompts", "Prompts"), icon: icons.pdf, path: "prompts", right: "prompts.view", key: "n", group: "gateway" },
  { id: "tools", label: () => t("shell.page.tools", "Tools"), icon: icons.tools, path: "tools", right: "tools.view", key: "t", group: "gateway" },
  { id: "sources", label: () => t("shell.page.sources", "Sources"), icon: icons.source, path: "sources", right: "sources.view", key: "r", group: "gateway" },
  { id: "limits", label: () => t("shell.page.limits", "Limits"), icon: icons.limit, path: "limits", right: "limits.view", key: "i", group: "gateway" },
  {
    id: "members",
    label: () => t("common.members", "Members"),
    icon: icons.members,
    path: "members",
    right: "project.members.view",
    key: "e",
    group: "administration",
  },
  {
    id: "service-accounts",
    label: () => t("shell.page.serviceAccounts", "Service accounts"),
    icon: icons.serviceAccount,
    path: "service-accounts",
    right: "service_accounts.view",
    key: "v",
    group: "administration",
  },
  {
    id: "audit-log",
    label: () => t("shell.page.auditLog", "Audit log"),
    icon: icons.audit,
    path: "audit-log",
    right: "project.audit_log.view",
    key: "a",
    group: "administration",
  },
  {
    id: "settings",
    label: () => t("common.settings", "Settings"),
    icon: icons.settings,
    path: "settings",
    right: "project.view",
    key: "p",
    group: "administration",
  },
];

export const projectPath = (org: string, project: string) => `/orgs/${org}/projects/${project}`;

export const placePath = (place: LastPlace) => (place.project ? projectPath(place.org, place.project) : orgPath(place.org));
