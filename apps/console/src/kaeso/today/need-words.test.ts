import { describe, expect, it } from "vitest";
import { need } from "~/test/fixtures/overview";
import { applyLanguage } from "~/test/language";
import { needSaid, needsTitle, type NeedNames } from "./need-words";

const ORG: NeedNames = {
  org: "org_1",
  project: undefined,
  logs: true,
  day: "2026-10-15",
  zone: "UTC",
  projectName: () => "Checkout",
  providerName: () => "OpenAI",
};
const HERE: NeedNames = { ...ORG, project: "proj_checkout" };
const budget = {
  kind: "budget",
  level: "project",
  measures: "spend_budget",
  currency: "USD",
  amount: "68",
  used: "62",
  percent: 92,
  hard: true,
  due: "2026-10-17T09:00:00Z",
} as const;

describe("what waits for somebody, in words", () => {
  it("says why a provider key doesn't work, and leads to replacing it only for who may", () => {
    const key = {
      kind: "provider_key",
      credential_id: "cred_1",
      name: "Support team",
      provider: "openai",
      auth_error: null,
      failed_today: 50,
      since: "2026-10-15T08:12:00Z",
    } as const;
    expect(needSaid(need(key), ORG)).toEqual({
      title: "OpenAI refuses the key Support team",
      detail: "50 requests failed today, since 08:12",
      href: "/orgs/org_1/providers?replace=cred_1",
    });
    expect(needSaid(need({ ...key, auth_error: "signed_out", failed_today: null, since: "2026-10-12T08:12:00Z", can_act: false }), ORG)).toEqual({
      title: "Support team is signed out",
      detail: "since 12 October",
      href: "/orgs/org_1/providers",
    });
  });

  it("says times and days by the install's clocks", () => {
    const since = (at: string, day: string, zone: string) =>
      needSaid(
        need({ kind: "provider_key", credential_id: "cred_1", name: "Support team", provider: "openai", auth_error: null, failed_today: null, since: at }),
        {
          ...ORG,
          day,
          zone,
        },
      ).detail;
    // Half past midnight in Berlin, still the day before in UTC.
    expect(since("2026-01-14T23:30:00Z", "2026-01-15", "Europe/Berlin")).toBe("since 00:30");
    expect(since("2026-07-14T22:30:00Z", "2026-07-15", "Europe/Berlin")).toBe("since 00:30");
    expect(since("2026-07-14T21:30:00Z", "2026-07-15", "Europe/Berlin")).toBe("since 14 July");
    expect(needSaid(need({ ...budget, due: "2026-10-15T22:30:00Z" }), { ...ORG, zone: "Europe/Berlin" }).detail).toBe("92% of $68 used, enough until tomorrow");
  });

  it("tells failures that are over from those that go on, and doesn't name a project on its own page", () => {
    const failed = {
      kind: "failures",
      since: "2026-10-15T09:00:00Z",
      until: "2026-10-15T10:00:00Z",
      requests: 141,
      errors: 64,
      reason: { error_kind: "overloaded", status: 529, provider: "anthropic", count: 60 },
    } as const;
    expect(needSaid(need(failed), ORG)).toMatchObject({ title: "Checkout failed for an hour", detail: "64 of 141 requests, well again since 10:00" });
    expect(needSaid(need(failed), HERE).title).toBe("Requests failed for an hour");
    expect(needSaid(need({ ...failed, until: null }), ORG)).toEqual({
      title: "Checkout is failing",
      detail: "64 of 141 requests, since 09:00, Provider overloaded",
      href: "/orgs/org_1/projects/proj_checkout/logs?from=2026-10-15&to=2026-10-15&failed=true",
    });
  });

  it("says how long a budget lasts, or that it is used up, in the budget's own unit", () => {
    expect(needSaid(need(budget), ORG)).toEqual({
      title: "Checkout runs out of budget",
      detail: "92% of $68 used, enough until Saturday",
      href: "/orgs/org_1/projects/proj_checkout/limits",
    });
    expect(needSaid(need({ ...budget, percent: 104, due: null }), HERE)).toMatchObject({
      title: "This project has used up a budget",
      detail: "104% of $68 used, requests are refused",
    });
    expect(
      needSaid(need({ ...budget, level: "group", measures: "token_budget", currency: null, amount: "2000000", due: "2026-11-20T00:00:00Z" }), ORG),
    ).toEqual({
      title: "A group runs out of budget",
      detail: "92% of 2M tokens used, enough until 20 November",
      href: "/settings/orgs/org_1/limits",
    });
  });

  it("names models that go, new ones, tools, sign-ins, keys and webhooks, each with where it is seen to", () => {
    const said = (what: Parameters<typeof need>[0]) => Object.values(needSaid(need(what), ORG));
    expect(said({ kind: "model_retiring", provider: "openai", model_id: "gpt-5", name: "GPT-5", replacement: "gpt-6", shutdown_on: "2026-11-01" })).toEqual([
      "GPT-5 shuts down on 1 November",
      "used by Checkout, gpt-6 takes its place",
      "/orgs/org_1/projects/proj_checkout/models?tab=retiring",
    ]);
    expect(
      said({ kind: "model_retiring", provider: "openai", model_id: "gpt-5", name: null, replacement: null, shutdown_on: null, projects_total: 3 }),
    ).toEqual(["gpt-5 has been shut down", "in 3 projects", "/orgs/org_1/projects/proj_checkout/models?tab=retiring"]);
    expect(said({ kind: "model_line", catalogue_model_id: "cm_1", provider: "openai", line: "GPT mini", from: "gpt-5.4-mini", to: "gpt-6-mini" })).toEqual([
      "GPT mini has a new model",
      "gpt-6-mini in place of gpt-5.4-mini, Checkout",
      "/orgs/org_1/projects/proj_checkout/models?model=cm_1",
    ]);
    expect(said({ kind: "tool_change", server_id: "mcp_1", name: "GitHub", tools: 2 })).toEqual([
      "GitHub changed 2 tools",
      "Nobody can call them until you approve",
      "/orgs/org_1/mcp-servers?server=mcp_1",
    ]);
    expect(said({ kind: "mcp_sign_in", server_id: "mcp_1", name: "GitHub" })).toEqual([
      "GitHub is signed out",
      "Its tools need the sign-in again",
      "/orgs/org_1/mcp-servers?server=mcp_1",
    ]);
    expect(said({ kind: "key_expiring", api_key_id: "key_1", name: "web", due: "2026-10-18T00:00:00Z" })).toEqual([
      "The API key web expires",
      "on Sunday, Checkout",
      "/orgs/org_1/projects/proj_checkout/keys?key=key_1",
    ]);
    expect(said({ kind: "webhook_off", webhook_id: "wh_1", name: "Alerts", last_status: 500 })).toEqual([
      "The webhook Alerts is off",
      "Its receiver answered 500 at the last of 20 tries",
      "/settings/orgs/org_1/webhooks",
    ]);
    expect(said({ kind: "webhook_off", webhook_id: "wh_1", name: "Alerts", last_status: null })[1]).toBe("Its receiver couldn't be reached 20 times in a row");
  });

  it("counts in words while there are few, and speaks German whole sentences", async () => {
    expect([0, 1, 3, 12].map(needsTitle)).toEqual(["Nothing needs you", "One thing needs you", "Three things need you", "12 things need you"]);
    await applyLanguage("de");
    expect([0, 3].map(needsTitle)).toEqual(["Nichts zu tun", "Drei Dinge zu tun"]);
    expect(needSaid(need({ ...budget, level: "org" }), ORG).title).toBe("Der Organisation geht das Budget aus");
    await applyLanguage("en");
  });

  it("leads to the failures in Analytics where the reader may not open the requests", () => {
    const failing = need({ kind: "failures", since: "2026-10-15T09:00:00Z", until: null, requests: 100, errors: 40, reason: null });
    expect(needSaid(failing, { ...ORG, logs: false }).href).toMatch(/\/analytics\?metric=errors&period=today$/);
  });

  it("says as much as it knows: of a key without a moment, of failures on their own page, and of what no project names", () => {
    const key = { kind: "provider_key", credential_id: "cred_1", name: "Support team", provider: "openai", failed_today: null, since: null } as const;
    expect(needSaid(need({ ...key, auth_error: "no_api_access" }), ORG)).toMatchObject({ title: "Support team has no API access", detail: "OpenAI" });
    const failing = { kind: "failures", since: null, until: null, requests: 100, errors: 40, reason: null } as const;
    expect(needSaid(need(failing), HERE)).toMatchObject({ title: "Requests are failing", detail: "40 of 100 requests" });
    expect(needSaid(need({ ...failing, projects: [] }), ORG).href).toBe("/orgs/org_1/analytics?metric=errors&period=today");
    expect(needSaid(need({ ...budget, measures: "request_budget", currency: null, amount: "5000", due: null }), ORG).detail).toBe("92% of 5,000 requests used");
    const nowhere = { projects: [], projects_total: 0 };
    const model = { kind: "model_retiring", provider: "openai", model_id: "gpt-6-luna", name: null, shutdown_on: "2026-11-01", replacement: null } as const;
    expect(needSaid(need({ ...model, ...nowhere }), ORG)).toMatchObject({ detail: "", href: "/orgs/org_1/projects" });
    const line = { kind: "model_line", catalogue_model_id: "mod_1", provider: "openai", line: "GPT Sol", from: "a", to: "b" } as const;
    expect(needSaid(need({ ...line, ...nowhere }), ORG).href).toBe("/orgs/org_1/projects");
    const expiring = { kind: "key_expiring", api_key_id: "key_1", name: "web", due: null } as const;
    expect(needSaid(need({ ...expiring, ...nowhere }), ORG)).toMatchObject({ detail: "", href: "/orgs/org_1/projects" });
    expect(needsTitle(2)).toBe("Two things need you");
  });

  it("says today's end by its time and tomorrow's as such, as a person would, in every language", async () => {
    const until = (due: string) => needSaid(need({ ...budget, due }), ORG).detail;
    const expires = (due: string) => needSaid(need({ kind: "key_expiring", api_key_id: "key_1", name: "web", due }), HERE).detail;
    const all = () => ["2026-10-15T18:40:00Z", "2026-10-16T00:00:00Z", "2026-10-17T09:00:00Z"].flatMap((due) => [until(due), expires(due)]);
    expect(all()).toEqual([
      "92% of $68 used, enough until 18:40 today",
      "today at 18:40",
      "92% of $68 used, enough until tomorrow",
      "tomorrow",
      "92% of $68 used, enough until Saturday",
      "on Saturday",
    ]);
    await applyLanguage("de");
    expect(
      all()
        .slice(0, 4)
        .map((x) => x.replace(/^.*verbraucht, /, "")),
    ).toEqual(["reicht heute bis 18:40 Uhr", "heute um 18:40 Uhr", "reicht bis morgen", "morgen"]);
    await applyLanguage("zh-CN");
    expect(
      all()
        .slice(0, 4)
        .map((x) => x.replace(/^.*%，/, "，")),
    ).toEqual(["，可用到今天 18:40", "今天 18:40", "，可用到明天", "明天"]);
    // A space between a Latin name and Chinese, none after a Chinese word.
    expect(needSaid(need(budget), ORG).title).toBe("Checkout 的预算即将用完");
    expect(needSaid(need({ ...budget, percent: 104, due: null }), HERE).title).toBe("此项目的预算已用完");
    await applyLanguage("en");
  });
});
