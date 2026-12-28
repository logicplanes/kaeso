import { QueryClientProvider, useQuery } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { SavedSwitch } from "~/kaeso/saved-switch";
import { queryClient } from "~/query";
import { ORG, project, signedIn } from "~/test/fixtures";
import { instanceFeedback, instanceSettings, instanceUser, updates, usageReport } from "~/test/fixtures/instance-account";
import { notificationSettings } from "~/test/fixtures/notifications";
import { logSettings, notifications, security, sso } from "~/test/fixtures/org";
import { externalSource, logSettings as projectLogSettings, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, page } from "~/test/network";
import { renderApp } from "~/test/render";

interface Case {
  name: string;
  at: string;
  /** Where the page reads the setting, and where the switch writes it. */
  reads: string;
  writes?: string;
  method?: "PATCH" | "PUT";
  off: object;
  on: object;
  /** It is on when the page opens. */
  startsOn?: boolean;
  prepare?: () => void;
}

const P = "orgs/:org/projects/:project";
const settingsOf = (tail: string) => `/settings/orgs/${ORG}/${tail}`;
const inProject = () => {
  projectData();
  on("GET", `${P}/logs/settings`, projectLogSettings());
};

const onUpdates = () => {
  on("GET", "instance/updates", updates());
  on("GET", "instance/updates/jobs", page([]));
};

const CASES: Case[] = [
  { name: "Log request content", at: settingsOf("logging"), reads: "orgs/:org/logs/settings", off: logSettings({ content_logging: false }), on: logSettings() },
  {
    name: "Keep media",
    at: settingsOf("logging"),
    reads: "orgs/:org/logs/settings",
    off: logSettings({ keep_media: false }),
    on: logSettings({ keep_media: true }),
  },
  {
    name: "Response cache",
    at: settingsOf("logging"),
    reads: "orgs/:org/response-cache",
    off: { allowed: false, available: true },
    on: { allowed: true, available: true },
  },
  { name: "Stored responses", at: settingsOf("logging"), reads: "orgs/:org/stored-responses", off: { allowed: false }, on: { allowed: true } },
  {
    name: "Require single sign-on",
    at: settingsOf("security"),
    reads: "orgs/:org/security",
    writes: "orgs/:org/security/require-sso",
    method: "PUT",
    off: security({ sso: sso(), require_sso: false }),
    on: security({ sso: sso(), require_sso: true }),
    startsOn: true,
  },
  {
    name: "Require two-factor authentication",
    at: settingsOf("security"),
    reads: "orgs/:org/security",
    writes: "orgs/:org/security/require-2fa",
    method: "PUT",
    off: security({ require_2fa: false }),
    on: security({ require_2fa: true }),
    startsOn: true,
  },
  {
    name: "Unlimited key lifetime",
    at: settingsOf("security"),
    reads: "orgs/:org/security",
    writes: "orgs/:org/security/key-policy",
    method: "PUT",
    off: security({ max_key_lifetime_days: 90 }),
    on: security({ max_key_lifetime_days: null }),
  },
  {
    name: "Log request content",
    at: projectPath("settings"),
    reads: `${P}/logs/settings`,
    off: projectLogSettings({ content_logging: false, effective_content_logging: false }),
    on: projectLogSettings({ content_logging: true, effective_content_logging: true }),
    startsOn: true,
    prepare: inProject,
  },
  { name: "Cost in replies", at: projectPath("settings"), reads: `${P}/usage-cost`, off: { enabled: false }, on: { enabled: true }, prepare: inProject },
  {
    name: "Stored responses",
    at: projectPath("settings"),
    reads: `${P}/stored-responses`,
    off: { enabled: false, org_allowed: true },
    on: { enabled: true, org_allowed: true },
    prepare: inProject,
  },
  {
    name: "Response cache",
    at: projectPath("settings"),
    reads: `${P}/response-cache`,
    off: { enabled: false, effective: false, available: true, org_allowed: true, ttl_seconds: 3600 },
    on: { enabled: true, effective: true, available: true, org_allowed: true, ttl_seconds: 3600 },
    prepare: inProject,
  },
  {
    name: "Use the organization's key lifetime",
    at: projectPath("settings"),
    reads: P,
    writes: `${P}/key-policy`,
    method: "PUT",
    off: project({ max_key_lifetime_days: 30 }),
    on: project({ max_key_lifetime_days: null }),
    prepare: inProject,
  },
  {
    name: "Keep prompts and replies",
    at: projectPath("sources?source=src_claude"),
    reads: `${P}/sources/:source`,
    off: externalSource({ content: false }),
    on: externalSource({ content: true }),
    prepare: () => {
      projectData();
      on("GET", `${P}/sources`, page([externalSource()]));
    },
  },
  {
    name: "Weekly summary",
    at: "/settings/account/notifications",
    reads: "me/notifications",
    method: "PUT",
    off: notificationSettings({ deliveries: { weekly_summary: "off" } }),
    on: notificationSettings({ deliveries: { weekly_summary: "now" } }),
  },
  {
    name: "Allow shared links",
    at: "/settings/instance/general",
    reads: "instance/settings",
    off: instanceSettings({ shared_links: false }),
    on: instanceSettings({ shared_links: true }),
  },
  {
    name: "Organizations can be deleted",
    at: "/settings/instance/general",
    reads: "instance/settings",
    off: instanceSettings({ org_deletion: false }),
    on: instanceSettings({ org_deletion: true }),
  },
  {
    name: "Fetch exchange rates",
    at: "/settings/instance/general",
    reads: "instance/settings",
    off: instanceSettings({ exchange_rates: { ...instanceSettings().exchange_rates, fetch: false } }),
    on: instanceSettings({ exchange_rates: { ...instanceSettings().exchange_rates, fetch: true } }),
  },
  {
    name: "Anonymous usage report",
    at: "/settings/instance/updates",
    reads: "instance/usage-report",
    off: usageReport({ enabled: false }),
    on: usageReport({ enabled: true }),
    prepare: onUpdates,
  },
  {
    name: "Feedback from the console",
    at: "/settings/instance/updates",
    reads: "instance/feedback",
    off: instanceFeedback({ enabled: false }),
    on: instanceFeedback({ enabled: true }),
    prepare: onUpdates,
  },
  {
    name: "Instance admin",
    at: "/settings/instance/users?user=usr_grace",
    reads: "instance/users/:user",
    writes: "instance/users/:user/instance-admin",
    method: "PUT",
    off: instanceUser({ id: "usr_grace", is_instance_admin: false }),
    on: instanceUser({ id: "usr_grace", is_instance_admin: true }),
  },
];

const label = (c: Case) => `${c.name}, ${c.at}`;

async function open(c: Case) {
  signedIn();
  c.prepare?.();
  let changed = false;
  // After the change nothing is read again: only the answer can tell the page.
  on("GET", c.reads, () => (changed ? new Promise(() => {}) : c.startsOn ? c.on : c.off));
  let answer: (reply: unknown) => void = () => {};
  on(c.method ?? "PATCH", c.writes ?? c.reads, () => {
    changed = true;
    return new Promise((resolve) => (answer = resolve));
  });
  const { user } = await renderApp(c.at);
  const find = () => screen.getByRole("switch", { name: c.name });
  await screen.findByRole("switch", { name: c.name });
  const before = !!c.startsOn;
  await waitFor(() => expect(find()).toHaveAttribute("aria-checked", String(before)));
  await user.click(find());
  await waitFor(() => expect(find()).toHaveAttribute("data-saving", before ? "off" : "on"));
  return { find, before, answer: (reply: unknown) => answer(reply) };
}

describe("a switch that saves", () => {
  it.each(CASES.map((c) => [label(c), c] as const))("goes along when pressed and says what is set: %s", async (_, c) => {
    const { find, before, answer } = await open(c);
    expect(find(), "not set yet").toHaveAttribute("aria-checked", String(before));
    expect(notifications().queryByRole("listitem")).not.toBeInTheDocument();
    answer(before ? c.off : c.on);
    await waitFor(() => expect(find()).toHaveAttribute("aria-checked", String(!before)));
    expect(find()).not.toHaveAttribute("data-saving");
  });

  it("changes what the page says about the setting with the switch, before the page is read again", async () => {
    const c = CASES.find((x) => x.at === projectPath("settings") && x.name === "Log request content") as Case;
    const { answer } = await open(c);
    expect(screen.getByText("Bodies are kept for the organization's content retention.")).toBeInTheDocument();
    answer(c.off);
    expect(await notifications().findByText("Content logging turned off")).toBeInTheDocument();
    expect(screen.getByText("Only metadata is kept: timing, tokens, cost and errors.")).toBeInTheDocument();
    expect(screen.getByText("Media is kept only where request content is logged.")).toBeInTheDocument();
  });

  it("goes back when the change is refused, with the reason", async () => {
    const c = CASES.find((x) => x.name === "Require two-factor authentication") as Case;
    const { find, answer } = await open(c);
    answer(apiError(409, "conflict", "Your provider signs members in without a second factor."));
    expect(await notifications().findByText(/Your provider signs members in/)).toBeInTheDocument();
    await waitFor(() => expect(find()).not.toHaveAttribute("data-saving"));
    expect(find()).toBeChecked();
    expect(within(document.body).queryByText(/no longer required/)).not.toBeInTheDocument();
  });

  it("keeps what was saved until a list the answer isn't has been read again, then shows what that says", async () => {
    let read: (on: boolean) => void = () => {};
    let saved = false;
    const list = {
      queryKey: ["a list the answer isn't"],
      queryFn: () => (saved ? new Promise<boolean>((resolve) => (read = resolve)) : Promise.resolve(true)),
    };
    function Setting() {
      const now = useQuery(list);
      const save = () => {
        saved = true;
        void queryClient.invalidateQueries({ queryKey: list.queryKey });
        return Promise.resolve();
      };
      return now.isSuccess && <SavedSwitch aria-label="Setting" checked={now.data} save={save} />;
    }
    render(
      <QueryClientProvider client={queryClient}>
        <Setting />
      </QueryClientProvider>,
    );
    const setting = await screen.findByRole("switch", { name: "Setting" });
    expect(setting).toBeChecked();
    await userEvent.click(setting);
    await waitFor(() => expect(setting).not.toHaveAttribute("data-saving"));
    expect(setting).not.toBeChecked();
    // Somebody turned it on again in the meantime.
    read(true);
    await waitFor(() => expect(setting).toBeChecked());
  });
});
