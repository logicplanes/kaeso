import type {
  ExchangeRates,
  Membership,
  MyMembership,
  OrgView,
  ProjectRightsView,
  ProjectView,
  ProviderView,
  RightsCatalogue,
  RoleView,
  WhoAmI,
} from "~/api/generated/types";
import rightsCatalogue from "./fixtures/rights.json";
import roleList from "./fixtures/roles.json";
import providerList from "./fixtures/providers.json";
import { noContent, on, page } from "./network";
import { feedbackInfo, instanceFeedback, me, usageReport } from "./fixtures/instance-account";

export const ORG = "org_northwind";
export const PROJECT = "proj_checkout";
export const OTHER_PROJECT = "proj_support";
export const USER = "usr_ada";
export const NOW = "2026-10-15T12:00:00Z";

export const catalogue = rightsCatalogue as RightsCatalogue;
export const roles = roleList.data as RoleView[];
export const providers = providerList.data as ProviderView[];

const idsOf = (scope: "org" | "project") => catalogue[scope].categories.flatMap((c) => c.rights.map((r) => r.id));
export const ALL_ORG_RIGHTS = idsOf("org");
export const ALL_PROJECT_RIGHTS = idsOf("project");

export function user(overrides: Partial<WhoAmI["user"]> = {}): WhoAmI["user"] {
  return {
    id: USER,
    name: "Ada Okafor",
    email: "owner@example.com",
    state: "active",
    is_instance_admin: true,
    avatar_url: null,
    created_at: NOW,
    ...overrides,
  };
}

export function membership(overrides: Partial<Membership> = {}): Membership {
  return {
    org_id: ORG,
    org_name: "Northwind Labs",
    org_state: "active",
    org_deletion_due_at: null,
    org_avatar_url: null,
    role: { id: "owner", kind: "builtin", name: "Owner" },
    preset: "owner",
    rights: ALL_ORG_RIGHTS,
    project_rights: ALL_PROJECT_RIGHTS,
    can_mint_platform_keys: true,
    access: "all",
    sso: false,
    ...overrides,
  };
}

export function whoAmI(overrides: Partial<WhoAmI> = {}): WhoAmI {
  const who = overrides.user ?? user();
  const sso = overrides.session?.method === "oidc";
  return {
    user: who,
    totp_enabled: false,
    session: {
      id: "ses_current",
      method: "password",
      second_factor: false,
      sso_org: null,
      signed_in_at: NOW,
      last_used_at: NOW,
      expires_at: "2026-11-14T12:00:00Z",
    },
    managed_by: null,
    memberships: [membership()],
    can_create_orgs: true,
    can_administer_instance: who.is_instance_admin && !sso,
    org_deletion: { allowed: true, grace_days: 7 },
    locale: "auto",
    timezone: "UTC",
    request_logs: true,
    api_url: null,
    demo: false,
    legal: { imprint_url: null, privacy_url: null },
    usage_report_notice: false,
    feedback: false,
    announcements: false,
    ...overrides,
  } as WhoAmI;
}

export function myProject(overrides: Partial<MyMembership["projects"][number]> = {}): MyMembership["projects"][number] {
  return {
    id: PROJECT,
    name: "Checkout assistant",
    avatar_url: null,
    role: { id: "admin", kind: "builtin", name: "Admin" },
    preset: "admin",
    ...overrides,
  };
}

export function myMembership(overrides: Partial<MyMembership> = {}): MyMembership {
  return {
    org_id: ORG,
    org_name: "Northwind Labs",
    org_state: "active",
    org_deletion_due_at: null,
    org_avatar_url: null,
    org_currency: "USD",
    role: { id: "owner", kind: "builtin", name: "Owner" },
    preset: "owner",
    projects: [myProject(), myProject({ id: OTHER_PROJECT, name: "Support triage" })],
    last_owner: false,
    notifications_muted: false,
    ...overrides,
  };
}

export function project(overrides: Partial<ProjectView> = {}): ProjectView {
  return {
    allowed_networks: [],
    id: PROJECT,
    org_id: ORG,
    name: "Checkout assistant",
    content_logging: true,
    retries: 0,
    created_at: NOW,
    archived_at: null,
    avatar_url: null,
    max_key_lifetime_days: null,
    ...overrides,
  };
}

export function org(overrides: Partial<OrgView> = {}): OrgView {
  return {
    allowed_networks: [],
    id: ORG,
    name: "Northwind Labs",
    state: "active",
    content_logging: true,
    metadata_retention_days: 90,
    content_retention_days: 30,
    require_2fa: false,
    require_sso: false,
    created_at: NOW,
    avatar_url: null,
    deletion_due_at: null,
    max_key_lifetime_days: null,
    sso_default_preset: null,
    currency: "USD",
    ...overrides,
  };
}

export function myRights(rights: readonly string[] = ALL_PROJECT_RIGHTS, project = PROJECT): ProjectRightsView {
  return {
    project_id: project,
    user_id: USER,
    role: { id: "admin", kind: "builtin", name: "Admin" },
    rights: rights.map((right) => ({ right, sources: [{ kind: "owner" }] })),
  } as ProjectRightsView;
}

export interface SignedInOptions {
  session?: WhoAmI;
  memberships?: MyMembership[];
  projectRights?: readonly string[];
  projects?: ProjectView[];
}

/** The rates an install with the ECB's rates of one day holds; `usdOnly` is an install without any. */
export function exchangeRates(overrides: Partial<ExchangeRates> = {}, usdOnly = false): ExchangeRates {
  return {
    source: "ecb",
    fetching: true,
    day: usdOnly ? null : "2026-11-13",
    first_day: usdOnly ? null : "2026-08-20",
    checked_at: usdOnly ? null : "2026-11-13T15:10:00Z",
    rates: usdOnly
      ? [{ currency: "USD", per_usd: "1" }]
      : [
          { currency: "EUR", per_usd: "0.9" },
          { currency: "GBP", per_usd: "0.75" },
          { currency: "JPY", per_usd: "150" },
          { currency: "USD", per_usd: "1" },
        ],
    ...overrides,
  };
}

export function signedIn(options: SignedInOptions = {}): WhoAmI {
  const session = options.session ?? whoAmI();
  const memberships = options.memberships ?? [myMembership()];
  const projects = options.projects ?? [project(), project({ id: OTHER_PROJECT, name: "Support triage" })];
  on("GET", "auth/session", session);
  on("GET", "me/memberships", { data: memberships });
  // Long in use, so a period has others to be held against; a page about a new scope answers its own.
  on("GET", "orgs/:org/usage/span", { first_day: "2026-01-05", last_day: "2026-10-15" });
  on("GET", "orgs/:org/projects/:project/usage/span", { first_day: "2026-01-05", last_day: "2026-10-15" });
  on("GET", "me/whats-new", {
    current: "40.4.2",
    seen: "40.4.2",
    releases: [],
    running: {
      version: "40.4.2",
      published_at: "2026-10-01T12:00:00Z",
      prerelease: false,
      notes: "## Added\n\n- Search on every list.",
      url: "https://github.com/logicplanes/kaeso/releases/tag/v40.4.2",
      art: null,
    },
    updated: true,
  });
  on("POST", "me/whats-new/seen", noContent);
  on("GET", "me", () => me());
  on("GET", "me/exchange-rates", exchangeRates());
  on("GET", "instance/usage-report", usageReport());
  on("GET", "instance/feedback", instanceFeedback());
  on("GET", "instance/announcements", { enabled: true, shown: true, stopped_by: null });
  on("GET", "me/feedback", feedbackInfo());
  on("GET", "orgs/:org/security", {
    require_2fa: false,
    require_sso: false,
    sso: null,
    sso_default_role: null,
    sso_redirect_url: "https://console.northwind.test/platform/v1/auth/oidc/org_northwind/callback",
    saml_acs_url: "https://console.northwind.test/platform/v1/auth/saml/org_northwind/acs",
    saml_entity_id: "https://console.northwind.test/platform/v1/auth/saml/org_northwind/metadata",
    max_key_lifetime_days: null,
    shared_links: { allow: "members", max_days: 90 },
  });
  on("GET", "orgs/:org/rights", catalogue);
  on("GET", "orgs/:org/roles", page(roles));
  on("GET", "orgs/:org/providers", page(providers));
  on("GET", "orgs/:org", ({ params }: { params: Record<string, string> }) => org({ id: params.org ?? ORG }));
  on("GET", "orgs/:org/projects", page(projects));
  on("GET", "orgs/:org/deprecations", { data: [] });
  on("GET", "orgs/:org/projects/:project", ({ params }: { params: Record<string, string> }) => projects.find((p) => p.id === params.project) ?? project());
  on("GET", "orgs/:org/projects/:project/my-rights", ({ params }: { params: Record<string, string> }) =>
    myRights(options.projectRights ?? ALL_PROJECT_RIGHTS, params.project),
  );
  return session;
}

const BUILTIN_ROLES = { owner: "Owner", admin: "Admin", auditor: "Auditor", member: "Member" } as const;
type BuiltinRole = keyof typeof BUILTIN_ROLES;

export const without = (...rights: string[]): string[] => ALL_PROJECT_RIGHTS.filter((r) => !rights.includes(r));

export const ADMIN_ORG_RIGHTS = ALL_ORG_RIGHTS.filter((r) => r !== "billing.manage");

export function withRights(
  rights: string[],
  { role = "owner", session = {}, projectRights }: { role?: BuiltinRole; session?: Partial<WhoAmI>; projectRights?: readonly string[] } = {},
): WhoAmI {
  const grant = role === "owner" ? {} : { role: { id: role, kind: "builtin" as const, name: BUILTIN_ROLES[role] }, preset: role };
  return signedIn({ session: whoAmI({ memberships: [membership({ rights, ...grant })], ...session }), ...(projectRights ? { projectRights } : {}) });
}

export const asAdmin = (rights: string[] = ADMIN_ORG_RIGHTS, projectRights?: readonly string[]): WhoAmI =>
  withRights(rights, { role: "admin", ...(projectRights ? { projectRights } : {}) });

export function signedOut(): void {
  on("GET", "auth/session", () => new Response(JSON.stringify({ error: { type: "authentication", message: "Sign in to continue." } }), { status: 401 }));
}
