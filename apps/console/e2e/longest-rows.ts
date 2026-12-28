// The longest a phone's rows get: every badge at once, long names and roles, large counts. Whole answers rather than changes
// to real ones, so the check doesn't hang on what an install holds.
const AT = "2026-03-08T20:20:30Z";
const PAST = "2026-09-01T12:00:00Z";
const inDays = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();
const NAME = "checkout-web-production-eu-central-frankfurt-blue-green-deployment";
const ROLE = "Kundendienst-Eskalationsassistenz für die europäischen Großkunden";
const person = { kind: "user", id: "usr_00000000000000000000000001" };
const grant = (name: string) => ({
  role: { id: "role_long", kind: "custom", name },
  preset: null,
  rights_added: ["limits.view"],
  rights_removed: [],
  rights: ["project.view"],
  group_rights: [],
});
const page = (data: unknown[]) => ({ data, has_more: false, next_cursor: null });

const source = (over: object) => ({
  id: "src_00000000000000000000000001",
  project_id: "",
  kind: "claude_code",
  name: `${NAME} (Claude Code)`,
  key: "sk-kso-src-QcMvN2…n4Mw",
  user_id: person.id,
  service_account_id: null,
  match_members: false,
  content: false,
  status: "waiting",
  first_event_at: AT,
  last_event_at: AT,
  last_error_at: null,
  last_error: null,
  activity: [0, 1, 2, 3].map((d) => ({ day: inDays(-d).slice(0, 10), requests: 128_400 * (d + 1), tool_calls: 0, refused: 128_400, duplicates: 0 })),
  ingest_url: "https://kaeso.example.com/ingest",
  created_by: person.id,
  disabled_at: null,
  archived_at: null,
  created_at: AT,
  ...over,
});
const account = (over: object) => ({
  id: "svc_00000000000000000000000001",
  project_id: "",
  name: NAME,
  grant: grant(ROLE),
  created_by: person.id,
  archived_at: PAST,
  created_at: AT,
  ...over,
});
const alias = (over: object) => ({
  id: "alias_00000000000000000000000001",
  name: "checkout-assistant-primary-reply-with-fallbacks-for-peak-traffic",
  route: { type: "model", model: "model_1", fallback: null, fall_back_on: ["unavailable"], timeout_seconds: null },
  models: [{ catalogue_model_id: "model_1", target: null }],
  shadows_model: true,
  spelled_like: ["checkout-assistant"],
  created_at: AT,
  updated_at: AT,
  ...over,
});
const key = (over: object) => ({
  id: "key_00000000000000000000000001",
  project_id: "",
  name: NAME,
  principal: person,
  access: "both",
  tools: true,
  redacted: "sk-kso-Kxg72u…9qk7",
  state: "active",
  expires_at: inDays(5),
  last_used_at: AT,
  created_by: person,
  created_at: AT,
  rotated_from: null,
  replaced_by: null,
  allowed_networks: [],
  ...over,
});
const limit = (over: object) => ({
  id: "lim_00000000000000000000000001",
  level: "project",
  subject: { type: "project", id: "proj_00000000000000000000000001" },
  kind: "spend_budget",
  model: null,
  models: [],
  providers: ["anthropic", "openai"],
  period: "month",
  rolling: null,
  reset_hour: 0,
  week_starts_on: "monday",
  reset_day: 1,
  measure: "all",
  window_start: AT,
  amount: "1250000.00",
  currency: "USD",
  hard: true,
  alert_thresholds: [50, 80, 100],
  used: "1249999.99",
  observed: "1249999.99",
  resets_at: inDays(20),
  description: "monthly spend budget",
  created_at: AT,
  updated_at: AT,
  revision: 1,
  group: null,
  each_member: false,
  projects: [],
  ...over,
});
const retiring = (over: object) => ({
  id: "model_00000000000000000000000001",
  provider: "mistral",
  model_id: "labs-devstral-small-2512-preview-for-long-names",
  state: "retired",
  days_left: -268,
  lifecycle: {
    announced_on: "2026-02-27",
    deprecated_on: "2026-02-27",
    shutdown_on: "2026-03-31",
    replacement: "mistral-medium-3-5-long-context",
    source: null,
  },
  replacement: null,
  aliases: [],
  usage: { requests: 12_345_678, keys: [], members: [], service_accounts: [], clients: [], daily: [] },
  ...over,
});
const server = (over: object) => ({
  id: "mcp_00000000000000000000000001",
  handle: "linear",
  name: "Linear issue tracker for the Northwind checkout team and its partners",
  url: "https://mcp.internal.tools.example.com/very/long/path/to/the/server",
  auth_method: "oauth",
  credential_mode: "per_member",
  connected: false,
  status: "unreachable",
  tools: 128,
  tools_on: 127,
  tools_held: 12,
  calls_7d: 12_345_678,
  last_call_at: AT,
  ...over,
});
const tool = (over: object) => ({
  id: "tool_00000000000000000000000001",
  server: "mcp_00000000000000000000000001",
  server_handle: "linear",
  server_name: "Linear issue tracker for the Northwind checkout team and its partners",
  name: "archive_every_completed_issue_of_a_project_and_its_sub_issues",
  exposed_name: "linear__archive_every_completed_issue_of_a_project_and_its_sub_issues",
  title: null,
  description: "Archives every completed issue of a project together with its sub-issues, comments and attached files.",
  input_schema: { type: "object" },
  annotations: { destructiveHint: true },
  state: "changed",
  enabled: true,
  offered: false,
  calls_7d: 12_345_678,
  last_call_at: AT,
  ...over,
});

const member = (over: object) => ({
  id: "mem_00000000000000000000000001",
  user: { id: person.id, email: `${NAME}@example.com`, name: "Aleksandra Brzęczyszczykiewicz-Wiśniewska", state: "deactivated", avatar_url: null },
  grant: grant(ROLE),
  own_role: true,
  joined_at: AT,
  ...over,
});

const limits = (n: string) =>
  page([limit({ id: `lim_${n}a` }), limit({ id: `lim_${n}b`, kind: "token_budget", currency: null, amount: "500000000", used: "499999999", hard: false })]);

/** The lists whose rows end in more than one piece, by the address that answers them under the organization's. */
export const LONGEST: Record<string, unknown> = {
  "projects/[^/]+/sources": page([source({}), source({ id: "src_2", status: "connected", archived_at: AT })]),
  "projects/[^/]+/service-accounts": page([account({}), account({ id: "svc_2", archived_at: null }), account({ id: "svc_3", grant: grant("Admin") })]),
  "projects/[^/]+/aliases": page([
    alias({}),
    alias({ id: "alias_2", shadows_model: false }),
    alias({ id: "alias_3", name: "fast", models: [{ catalogue_model_id: "model_1", target: "openai/gpt-6-sol" }] }),
  ]),
  "projects/[^/]+/keys": page([
    key({}),
    key({ id: "key_2", state: "expired", expires_at: PAST }),
    key({ id: "key_3", replaced_by: "key_1", expires_at: inDays(20) }),
  ]),
  // A project's page lists the organization's limits that count its requests under its own.
  "projects/[^/]+/limits": limits("1"),
  limits: limits("2"),
  "projects/[^/]+/deprecations": { ...page([retiring({}), retiring({ id: "model_2", state: "deprecated", days_left: 21 })]), soon: 2 },
  "projects/[^/]+/members": page([member({}), member({ id: "mem_2", user: { ...member({}).user, id: "usr_2" }, grant: grant("Admin") })]),
  "projects/[^/]+/mcp-servers": page([server({})]),
  "projects/[^/]+/tools": page([tool({}), tool({ id: "tool_2", state: "active", offered: true }), tool({ id: "tool_3", description: "", annotations: null })]),
};

/** Where a phone shows them, under a project's address; `org` under the organization's settings. */
export const LONGEST_PAGES = {
  project: [
    "/sources?scope=all",
    "/service-accounts?scope=all",
    "/models?tab=aliases",
    "/keys?scope=all",
    "/limits",
    "/models?tab=retiring",
    "/tools",
    "/tools?tab=servers",
    "/members",
  ],
  org: ["/limits"],
};
