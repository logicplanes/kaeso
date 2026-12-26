import { locale, t } from "~/i18n";

/** What people also call each page, by the page's id, so that a search for a budget finds the limits; the same page has the same words in every area. */
const read = (): Record<string, string> => ({
  overview: t("shell.words.overview", "home, dashboard, start, summary"),
  analytics: t("shell.words.analytics", "usage, cost, costs, spend, spending, requests, tokens, statistics, charts, reports"),
  logs: t("shell.words.logs", "requests, history, calls, traffic, errors, traces, log"),
  playground: t("shell.words.playground", "try, test, chat, compare"),
  evals: t("shell.words.evals", "evaluations, tests, datasets, quality, benchmark"),
  keys: t("shell.words.keys", "tokens, api tokens, secrets, credentials, access"),
  models: t("shell.words.models", "llm, ai, aliases, catalogue, prices, pricing"),
  prompts: t("shell.words.prompts", "templates, instructions"),
  tools: t("shell.words.tools", "mcp, functions, portal, connectors"),
  sources: t("shell.words.sources", "claude code, codex, observed, telemetry, integrations"),
  limits: t("shell.words.limits", "budget, budgets, quota, quotas, rate limits, caps, spending limits"),
  members: t("shell.words.members", "users, people, team, teammates, invites, invite, groups, roles, access"),
  "service-accounts": t("shell.words.serviceAccounts", "bots, robots, machine users, automation"),
  "audit-log": t("shell.words.auditLog", "history, changes, activity, who, events"),
  settings: t("shell.words.settings", "preferences, options, configuration, rename, delete, archive"),
  projects: t("shell.words.projects", "workspaces, apps"),
  providers: t("shell.words.providers", "provider keys, credentials, openai, anthropic, google, upstream"),
  "mcp-servers": t("shell.words.mcpServers", "tools, connectors, integrations"),
  general: t("shell.words.general", "name, rename, delete, settings"),
  security: t("shell.words.security", "password, two-factor, 2fa, passkeys, single sign-on, sso, sign-in"),
  guardrails: t("shell.words.guardrails", "filters, moderation, pii, masking, policies"),
  "platform-keys": t("shell.words.platformKeys", "admin keys, management api, tokens, automation"),
  webhooks: t("shell.words.webhooks", "alerts, notifications, callbacks, events"),
  "shared-links": t("shell.words.sharedLinks", "share, public, usage reports"),
  logging: t("shell.words.logging", "logs, retention, storage, privacy, bodies"),
  profile: t("shell.words.profile", "name, email, language, avatar, account"),
  sessions: t("shell.words.sessions", "devices, sign out, signed in"),
  agents: t("shell.words.agents", "mcp clients, ai agents, access"),
  connections: t("shell.words.connections", "apps, linked accounts, oauth"),
  memberships: t("shell.words.memberships", "organizations, leave"),
  notifications: t("shell.words.notifications", "emails, alerts"),
  appearance: t("shell.words.appearance", "theme, dark mode, light mode, language, colors"),
  desktop: t("shell.words.desktop", "app, mac, windows, linux, updates"),
  users: t("shell.words.users", "members, people, accounts, admins"),
  orgs: t("shell.words.orgs", "companies, teams, tenants"),
  updates: t("shell.words.updates", "upgrade, version, release, backup"),
  system: t("shell.words.system", "health, status, database, storage, disk, gateways"),
  about: t("shell.words.about", "version, what's new, license, changelog"),
});

let known: { language: string; words: Record<string, string[]> } | undefined;

export function pageWords(): Record<string, string[] | undefined> {
  const language = locale();
  if (known?.language === language) return known.words;
  const words = Object.fromEntries(Object.entries(read()).map(([id, list]) => [id, list.split(/\s*[,、]\s*/)]));
  known = { language, words };
  return words;
}
