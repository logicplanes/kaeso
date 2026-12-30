import { locale, t } from "~/i18n";

/** What people also call each page, by the page's id, so that a search for a budget finds the limits; the same page has the same words in every area. */
const read = (): Record<string, string> => ({
  overview: t("shell.pageWords.overview", "home, dashboard, start, summary"),
  analytics: t("shell.pageWords.analytics", "usage, cost, costs, spend, spending, requests, tokens, statistics, charts, reports"),
  logs: t("shell.pageWords.logs", "requests, history, calls, traffic, errors, traces, log"),
  playground: t("shell.pageWords.playground", "try, test, chat, compare"),
  evals: t("shell.pageWords.evals", "evaluations, tests, datasets, quality, benchmark"),
  keys: t("shell.pageWords.keys", "tokens, api tokens, secrets, credentials, access"),
  models: t("shell.pageWords.models", "llm, ai, aliases, catalogue, prices, pricing"),
  prompts: t("shell.pageWords.prompts", "templates, instructions"),
  tools: t("shell.pageWords.tools", "mcp, functions, portal, connectors"),
  sources: t("shell.pageWords.sources", "claude code, codex, observed, telemetry, integrations"),
  limits: t("shell.pageWords.limits", "budget, budgets, quota, quotas, rate limits, caps, spending limits"),
  members: t("shell.pageWords.members", "users, people, team, teammates, invites, invite, groups, roles, access"),
  "service-accounts": t("shell.pageWords.serviceAccounts", "bots, robots, machine users, automation"),
  "audit-log": t("shell.pageWords.auditLog", "history, changes, activity, who, events"),
  settings: t("shell.pageWords.settings", "preferences, options, configuration, rename, delete, archive"),
  projects: t("shell.pageWords.projects", "workspaces, apps"),
  providers: t("shell.pageWords.providers", "provider keys, credentials, openai, anthropic, google, upstream"),
  "mcp-servers": t("shell.pageWords.mcpServers", "tools, connectors, integrations"),
  general: t("shell.pageWords.general", "name, rename, delete, settings"),
  security: t("shell.pageWords.security", "password, two-factor, 2fa, passkeys, single sign-on, sso, sign-in"),
  guardrails: t("shell.pageWords.guardrails", "filters, moderation, pii, masking, policies"),
  "platform-keys": t("shell.pageWords.platformKeys", "admin keys, management api, tokens, automation"),
  webhooks: t("shell.pageWords.webhooks", "alerts, notifications, callbacks, events"),
  "shared-links": t("shell.pageWords.sharedLinks", "share, public, usage reports"),
  logging: t("shell.pageWords.logging", "logs, retention, storage, privacy, bodies"),
  profile: t("shell.pageWords.profile", "name, email, language, avatar, account"),
  sessions: t("shell.pageWords.sessions", "devices, sign out, signed in"),
  agents: t("shell.pageWords.agents", "mcp clients, ai agents, access"),
  connections: t("shell.pageWords.connections", "apps, linked accounts, oauth"),
  memberships: t("shell.pageWords.memberships", "organizations, leave"),
  notifications: t("shell.pageWords.notifications", "emails, alerts"),
  appearance: t("shell.pageWords.appearance", "theme, dark mode, light mode, language, colors"),
  desktop: t("shell.pageWords.desktop", "app, mac, windows, linux, updates"),
  users: t("shell.pageWords.users", "members, people, accounts, admins"),
  orgs: t("shell.pageWords.orgs", "companies, teams, tenants"),
  updates: t("shell.pageWords.updates", "upgrade, version, release, backup"),
  system: t("shell.pageWords.system", "health, status, database, storage, disk, gateways"),
  about: t("shell.pageWords.about", "version, release notes, license, source code, report a problem"),
});

let known: { language: string; words: Record<string, string[]> } | undefined;

export function pageWords(): Record<string, string[] | undefined> {
  const language = locale();
  if (known?.language === language) return known.words;
  const words = Object.fromEntries(Object.entries(read()).map(([id, list]) => [id, list.split(/\s*[,、]\s*/)]));
  known = { language, words };
  return words;
}
