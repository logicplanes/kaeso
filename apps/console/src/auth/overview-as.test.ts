import { describe, expect, it } from "vitest";
import { need, overview } from "~/test/fixtures/overview";
import { overviewAs } from "./overview-as";
import type { ViewAs } from "./view-as";

const as = (rights: string[], projects: Record<string, string[]> = {}): ViewAs => ({
  org: "org_1",
  kind: "member",
  id: "usr_lin",
  name: "Lin Park",
  role: { id: "member", kind: "builtin", name: "Member" },
  rights,
  everyProject: [],
  projects: new Map(Object.entries(projects)),
});
const budget = { kind: "budget", level: "project", projects: ["proj_a"], can_act: true } as const;
const ALL = overview({
  needs: {
    data: [
      need({ kind: "provider_key", name: "OpenAI" }),
      need(budget),
      need({ ...budget, level: "org" }),
      need({ kind: "failures", projects: ["proj_a", "proj_b"], projects_total: 2 }),
    ],
  },
});
const kinds = (o: ReturnType<typeof overviewAs>) => o.needs.data.map((x) => x.kind);

describe("an overview seen as someone else", () => {
  it("is the gateway's own answer outside a preview, and in another organization's", () => {
    expect(overviewAs("org_1", undefined, ALL, null)).toBe(ALL);
    expect(overviewAs("org_2", undefined, ALL, as([]))).toBe(ALL);
  });

  it("has neither the day nor the month without the right to usage, and only what waits in the person's own projects", () => {
    const seen = overviewAs("org_1", undefined, ALL, as(["org.view"], { proj_a: ["project.view", "limits.view", "usage.view"] }));
    expect([seen.today, seen.month]).toEqual([null, null]);
    expect(kinds(seen)).toEqual(["budget", "failures"]);
    expect(seen.needs.total).toBe(2);
    expect(seen.needs.data[1]).toMatchObject({ projects: ["proj_a"], projects_total: 1, can_act: false });
  });

  it("keeps what the organization's rights show", () => {
    const seen = overviewAs("org_1", undefined, ALL, as(["usage.org.view", "costs.org.view", "provider_credentials.view", "org.limits.view"]));
    expect(seen.month?.budget).toEqual(ALL.month?.budget);
    expect(seen.today).toBe(ALL.today);
    expect(kinds(seen)).toEqual(["provider_key", "budget"]);
  });

  it("asks a project's rights on its own page", () => {
    expect(overviewAs("org_1", "proj_a", ALL, as([], { proj_a: ["usage.view", "costs.view"] })).today).toBe(ALL.today);
    expect(overviewAs("org_1", "proj_b", ALL, as([], { proj_a: ["usage.view"] })).today).toBeNull();
  });

  it("has no costs without the right to them, and keeps the requests", () => {
    const seen = overviewAs("org_1", undefined, ALL, as(["usage.org.view"]));
    expect(seen.today?.so_far).toEqual({ ...ALL.today?.so_far, cost: null });
    expect(seen.month).toMatchObject({ requests: 6000, cost: null, projected_cost: null, budget: null });
    expect(JSON.stringify([seen.today, seen.month])).not.toMatch(/cost":("|\[)/);
  });

  it("has no budget without the right to limits, and tells no failures or their reason without the rights to them", () => {
    const budgeted = overview({
      month: { budget: { limit_id: "lim_1", currency: "USD", amount: "80", used: "60", hard: true, resets_at: null } },
      needs: {
        data: [
          need({ kind: "provider_key", projects: ["proj_a"], failed_today: 9 }),
          need({ kind: "failures", projects: ["proj_a"], reason: { error_kind: "timeout" } }),
        ],
      },
    });
    const seen = overviewAs("org_1", undefined, budgeted, as(["usage.org.view", "costs.org.view", "provider_credentials.view"], { proj_a: ["usage.view"] }));
    expect(seen.month).toMatchObject({ cost: "60", budget: null });
    expect(seen.needs.data).toMatchObject([{ failed_today: 9 }, { reason: null }]);
    const less = overviewAs("org_1", undefined, budgeted, as(["provider_credentials.view"], { proj_a: ["project.view"] }));
    expect(less.needs.data).toMatchObject([{ kind: "provider_key", failed_today: null }]);
  });
});
