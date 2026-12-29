import { describe, expect, it } from "vitest";
import type { OverviewMonth } from "~/api/generated/types";
import { monthOf } from "./month";

const month = (costs: number[], over: Partial<OverviewMonth> = {}): OverviewMonth =>
  ({
    requests: costs.length * 10,
    projected_requests: 310,
    cost: String(costs.reduce((a, v) => a + v, 0)),
    projected_cost: "62",
    days: costs.map((c, i) => ({ day: `2026-10-${String(i + 1).padStart(2, "0")}`, cost: String(c), requests: 10 })),
    budget: null,
    ...over,
  }) as OverviewMonth;
const budget = (amount: string) => ({ limit_id: "lim_1", currency: "USD", amount, used: "20", hard: true, resets_at: null });

describe("a month as a stair", () => {
  it("climbs day by day and goes on to where the month leads", () => {
    const m = monthOf(month(Array<number>(10).fill(2)), true, 0.5, "USD");
    expect([m.past, m.used, m.end, m.sums.length]).toEqual([10, 20, 62, 31]);
    expect(m.sums[9]).toBe(20);
    expect(m.sums[30]).toBeCloseTo(62);
  });

  it("says that a budget is used up, not that it lasts until today, also before the month can be foreseen", () => {
    const m = monthOf(month(Array<number>(10).fill(6), { budget: budget("40") }), true, 0.5, "USD");
    expect([m.gone, m.lastsUntil]).toEqual([true, undefined]);
    expect(monthOf(month([50], { projected_cost: null, budget: budget("40") }), true, 0.5, "USD").gone).toBe(true);
  });

  it("begins with the first day that has any use, and foresees nothing before three days tell", () => {
    const m = monthOf(month([0, 0, 0, 5, 5]), true, 0.2, "USD");
    expect([m.first, m.past, m.end, m.sums]).toEqual([4, 2, undefined, [5, 10]]);
    expect(m.top).toBe(24);
  });

  it("says until when a budget lasts that won't last the month, and nothing where it does", () => {
    const costs = Array<number>(10).fill(2);
    // 42 more in 21.5 days: 20 more are used up a good ten days on.
    expect(monthOf(month(costs, { budget: budget("40") }), true, 0.5, "USD").lastsUntil).toBe(20);
    expect(monthOf(month(costs, { budget: budget("80") }), true, 0.5, "USD").lastsUntil).toBeUndefined();
    expect(monthOf(month(costs, { budget: budget("80") }), true, 0.5, "USD").top).toBe(80);
  });

  it("counts requests for who may not see costs", () => {
    const m = monthOf(month(Array<number>(10).fill(2), { cost: null, projected_cost: null }), false, 0.5, "USD");
    expect([m.used, m.end, m.budget]).toEqual([100, 310, undefined]);
  });

  it("holds a budget in another currency against the month at the rate its use was counted at, or not at all", () => {
    const days = Array<number>(10).fill(2);
    const pounds = { ...budget("30"), currency: "GBP", used: "16" };
    expect(monthOf(month(days, { budget: pounds }), true, 0.5, "USD").budget).toBeCloseTo(37.5);
    const unknown = monthOf(month(days, { budget: { ...pounds, used: null } }), true, 0.5, "USD");
    expect([unknown.budget, unknown.lastsUntil]).toEqual([undefined, undefined]);
  });

  it("is nothing in money without its costs, and has no forecast the gateway doesn't have", () => {
    const blind = month([1, 1, 1, 1], { cost: null, projected_requests: null, budget: { ...budget("40"), currency: "GBP" } });
    const days = blind.days.map((d) => ({ ...d, cost: null }));
    const m = monthOf({ ...blind, days }, true, 0.5, "USD");
    expect([m.used, m.budget]).toEqual([0, undefined]);
    expect(monthOf(blind, false, 0.5, "USD").end).toBeUndefined();
  });
});
