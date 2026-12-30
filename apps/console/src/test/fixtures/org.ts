import { act, screen, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { showTooltipsAtOnce } from "~/test/tooltip-delay";
import type {
  CreatedKey_OrgKeyView,
  CredentialView,
  InviteView,
  LogJobView,
  MemberRights,
  MemberView,
  OrgKeyView,
  OrgLogSettings,
  SamlCertificate,
  SamlView,
  SecurityView,
  ServiceAccountView,
  SsoView,
  StorageView,
  UsageRow,
} from "~/api/generated/types";
import { ALL_ORG_RIGHTS, ALL_PROJECT_RIGHTS, NOW, PROJECT, USER } from "../fixtures";
import { apiError, on, page, type ApiRequest } from "../network";

export function member(overrides: Partial<Omit<MemberView, "user">> & { user?: Partial<MemberView["user"]> } = {}): MemberView {
  const { user, ...rest } = overrides;
  return {
    id: `mem_${user?.id ?? USER}`,
    joined_at: NOW,
    managed: false,
    grant: {
      role: { id: "owner", kind: "builtin", name: "Owner" },
      preset: "owner",
      rights: ALL_ORG_RIGHTS,
      project_rights: ALL_PROJECT_RIGHTS,
      rights_added: [],
      rights_removed: [],
      group_rights: [],
    },
    ...rest,
    user: { id: USER, name: "Ada Okafor", email: "owner@example.com", state: "active", avatar_url: null, ...user },
  };
}

export function roleGrant(id: string, name: string, rights: string[] = ["org.view"], projectRights: string[] = []): MemberView["grant"] {
  return { role: { id, kind: "builtin", name }, preset: id, rights, project_rights: projectRights, rights_added: [], rights_removed: [], group_rights: [] };
}

export function invite(overrides: Partial<InviteView> = {}): InviteView {
  return {
    id: "inv_1",
    email: "grace@example.com",
    status: "pending",
    sends_email: true,
    created_at: NOW,
    expires_at: "2026-11-05T12:00:00Z",
    invited_by: USER,
    role: { id: "member", kind: "builtin", name: "Member" },
    preset: "member",
    project_roles: [],
    ...overrides,
  };
}

export function platformKey(overrides: Partial<OrgKeyView> = {}): OrgKeyView {
  return {
    allowed_networks: [],
    id: "opk_terraform",
    name: "Terraform",
    redacted: "kso_org_…a1b2",
    state: "active",
    created_at: NOW,
    created_by: { kind: "user", id: USER },
    expires_at: null,
    last_used_at: null,
    ...overrides,
  };
}

export function createdPlatformKey(overrides: Partial<CreatedKey_OrgKeyView> = {}): CreatedKey_OrgKeyView {
  return { ...platformKey(), secret: "kso_org_secret_value", ...overrides };
}

export function credential(overrides: Partial<CredentialView> = {}): CredentialView {
  return {
    id: "cred_openai",
    name: "OpenAI production",
    provider: "openai",
    is_default: true,
    key_id: "mk_1",
    last4: "9f3c",
    auth_method: "api_key",
    account: null,
    auth_error: null,
    refused_at: null,
    projects: [],
    created_at: NOW,
    updated_at: NOW,
    created_by: { kind: "user", id: USER },
    last_used_at: null,
    ...overrides,
  };
}

export function ssoDomain(domain: string, verified = true): SsoView["domains"][number] {
  return {
    domain,
    verified,
    verified_at: verified ? NOW : null,
    record_name: `_kaeso-verify.${domain}`,
    record_value: "kaeso-verify=northwind-token",
  };
}

export const OWN_REDIRECT = "https://console.northwind.test/platform/v1/auth/oidc/org_northwind/callback";
export const SHARED_REDIRECT = "https://console.northwind.test/platform/v1/auth/oidc/callback";

export function sso(overrides: Partial<SsoView> = {}): SsoView {
  return {
    protocol: "oidc",
    saml: null,
    issuer: "https://login.northwind.test",
    client_id: "client-123",
    domains: [ssoDomain("northwind.test")],
    key_id: "mk_sso",
    redirect_url: OWN_REDIRECT,
    own_redirect: true,
    name: null,
    auto_redirect: false,
    require_email_verified: true,
    confirms_sign_in: true,
    ...overrides,
  };
}

export function samlCertificate(overrides: Partial<SamlCertificate> = {}): SamlCertificate {
  return {
    sha256: "3fa2c4e1b7d9a0f58c6e2d1b4a7f9c03e5d8b2a6f1c4e7d0a3b9c5f8e2d1a4b7",
    not_after: "2029-03-01T00:00:00Z",
    ...overrides,
  };
}

export function saml(overrides: Partial<SamlView> = {}): SamlView {
  return {
    sso_url: "https://login.northwind.test/saml/sso",
    certificates: [samlCertificate()],
    metadata_url: "https://login.northwind.test/saml/metadata",
    metadata_read_at: NOW,
    name_id_format: "email",
    email_attribute: null,
    name_attribute: "displayName",
    groups_attribute: null,
    idp_initiated: false,
    ...overrides,
  };
}

export function samlSso(overrides: Partial<SsoView> = {}): SsoView {
  return sso({
    protocol: "saml",
    issuer: "https://sts.northwind.test/tenant",
    client_id: "",
    key_id: "",
    saml: saml(),
    ...overrides,
  });
}

export function security(overrides: Partial<SecurityView> = {}): SecurityView {
  return {
    allowed_networks: [],
    require_2fa: false,
    require_sso: false,
    sso: null,
    sso_default_role: null,
    sso_redirect_url: OWN_REDIRECT,
    saml_acs_url: "https://console.northwind.test/platform/v1/auth/saml/org_northwind/acs",
    saml_entity_id: "https://console.northwind.test/platform/v1/auth/saml/org_northwind/metadata",
    max_key_lifetime_days: null,
    shared_links: { allow: "members", max_days: 90 },
    ...overrides,
  };
}

export function logSettings(overrides: Partial<OrgLogSettings> = {}): OrgLogSettings {
  return {
    content_logging: true,
    keep_media: false,
    media_bytes_per_request: 10_485_760,
    metadata_retention_days: 90,
    content_retention_days: 30,
    max_metadata_retention_days: 365,
    max_content_retention_days: 180,
    ...overrides,
  };
}

export function storage(overrides: Partial<StorageView> = {}): StorageView {
  return {
    entries: 1500,
    logical_bytes: 2_000_000,
    estimated_disk_bytes: 1_000_000,
    projects: [
      { project_id: PROJECT, entries: 1200, entries_with_content: 800, logical_bytes: 1_500_000, estimated_disk_bytes: 700_000 },
      { project_id: "proj_gone", entries: 300, entries_with_content: 100, logical_bytes: 500_000, estimated_disk_bytes: 300_000 },
    ],
    ...overrides,
  };
}

export function logJob(overrides: Partial<LogJobView> = {}): LogJobView {
  return {
    id: "job_1",
    kind: "deletion",
    state: "done",
    from: "2026-10-01T00:00:00Z",
    to: "2026-10-03T00:00:00Z",
    project_id: PROJECT,
    created_at: NOW,
    done_at: NOW,
    last_error: null,
    ...overrides,
  };
}

export function memberRights(overrides: Partial<MemberRights> = {}): MemberRights {
  return {
    user_id: USER,
    org: { role: { id: "owner", kind: "builtin", name: "Owner" }, rights: [{ right: "org.view", sources: [{ kind: "role" }] }], removed: [] },
    every_project: [],
    projects: [],
    ...overrides,
  };
}

export function usageRow(key: string, overrides: Partial<UsageRow> = {}): UsageRow {
  return {
    key,
    requests: 10,
    errors: 0,
    input_tokens: 100,
    output_tokens: 50,
    cache_read_tokens: 0,
    cache_write_tokens: 0,
    reasoning_tokens: 0,
    cost: null,
    tool_calls: 0,
    tool_call_errors: 0,
    unpriced: 0,
    media: { images: 0, characters: 0, audio_ms: 0, videos: 0, video_ms: 0 },
    currency: "USD",
    time_zone: "UTC",
    ...overrides,
    converted_cost: overrides.converted_cost !== undefined ? overrides.converted_cost : (overrides.cost ?? null),
  };
}

export function serviceAccount(overrides: Partial<ServiceAccountView> = {}): ServiceAccountView {
  return {
    id: "sa_bot",
    name: "Nightly bot",
    project_id: PROJECT,
    created_at: NOW,
    created_by: USER,
    archived_at: null,
    grant: {
      role: { id: "developer", kind: "builtin", name: "Developer" },
      preset: "developer",
      rights: [],
      rights_added: [],
      rights_removed: [],
      group_rights: [],
    },
    ...overrides,
  };
}

export const paged = page;

export const OTHER_USER = "usr_grace";
export const THIRD_USER = "usr_linus";

export function notifications() {
  return within(screen.getByRole("region", { name: "Notifications" }));
}

export async function hoverReason(user: UserEvent, element: HTMLElement, text: string | RegExp): Promise<HTMLElement> {
  act(() => showTooltipsAtOnce(true));
  try {
    // A pointer still resting on the button from the click that blocked it gets no enter event; a person moves onto it.
    await user.pointer({ target: element.parentElement ?? element });
    await user.hover(element);
    const tip = await screen.findByText(text, { selector: '[role="tooltip"], [role="tooltip"] *' });
    await user.unhover(element);
    return tip;
  } finally {
    act(() => showTooltipsAtOnce(false));
  }
}

export function membersData(list: MemberView[], rights: (user: string) => MemberRights = (user) => memberRights({ user_id: user })): void {
  on("GET", "orgs/:org/members", paged(list));
  on(
    "GET",
    "orgs/:org/members/:user",
    ({ params }: ApiRequest) => list.find((m) => m.user.id === params.user) ?? apiError(404, "not_found", "No such member."),
  );
  on("GET", "orgs/:org/members/:user/rights", ({ params }: ApiRequest) => rights(params.user ?? ""));
}

export async function fill(user: UserEvent, field: HTMLElement, text: string): Promise<void> {
  await user.click(field);
  await user.paste(text);
}
