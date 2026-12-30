import { describe, expect, it } from "vitest";
import {
  against,
  amount,
  course,
  daysShown,
  FACTS,
  grew,
  keyOf,
  movers,
  nth,
  seenAt,
  type Split,
  type SplitGroup,
  type SplitSum,
  standout,
  together,
  tones,
} from "./split";

const sum = (requests: number, cost: string | null = null): SplitSum => ({
  requests,
  errors: 1,
  input_tokens: 10,
  output_tokens: 5,
  cache_read_tokens: 3,
  cache_write_tokens: 2,
  cost,
  tool_calls: null,
});

const group = (key: string, now: number, was: number | null): SplitGroup => ({
  key,
  name: null,
  sum: sum(now + 7),
  compared: was === null ? null : sum(now),
  before: was === null ? null : sum(was),
  change: null,
  steps: {
    requests: [now, 7],
    errors: [1, 0],
    input_tokens: [10, 1],
    output_tokens: [5, 1],
    cache_read_tokens: [3, 1],
    cache_write_tokens: [2, 1],
    cost: null,
    tool_calls: null,
  },
  steps_before: null,
});

describe("a split of usage", () => {
  it("reads every measure from an answer, and tokens of all four kinds", () => {
    expect(amount(sum(9, "1.25"), "cost")).toBe(1.25);
    expect(amount(sum(9), "cost")).toBe(0);
    expect(amount(sum(9), "tokens")).toBe(20);
    expect(amount(null, "requests")).toBe(0);
    const { steps } = group("a", 4, 2);
    expect(course(steps, "tokens")).toEqual([20, 4]);
    expect(course(steps, "requests")).toEqual([4, 7]);
    expect(course(steps, "cost")).toEqual([0, 0]);
    expect(course(null, "cost")).toEqual([]);
  });

  it("compares the whole days only, never the day still running", () => {
    expect(against(group("a", 116, 100), "requests", "whole")).toEqual({ kind: "changed", ratio: expect.closeTo(0.16) as number, by: 16 });
  });

  it("says new and gone in place of a percentage, and nothing where too little was counted before", () => {
    expect(against(group("a", 5, 0), "requests", "whole")).toEqual({ kind: "new" });
    expect(against(group("a", 0, 5), "requests", "whole")).toEqual({ kind: "gone" });
    expect(against(group("a", 5, 5), "requests", "part")).toEqual({ kind: "unknown" });
    expect(against(group("a", 5, null), "requests", "none")).toEqual({ kind: "unknown" });
  });

  it("lets nothing stand out where everything doubles, and at most two that ran ahead of the rest", () => {
    const doubled = [group("a", 120, 60), group("b", 80, 40)];
    expect(tones(doubled, group("all", 200, 100), "requests", "whole").size).toBe(0);
    const groups = [group("a", 60, 20), group("b", 50, 15), group("c", 40, 12), group("d", 10, 40), group("e", 40, 38)];
    const named = (counted: "whole" | "part") => [...tones(groups, group("all", 200, 125), "requests", counted)].map(([g, tone]) => [g.key, tone]);
    expect(named("whole")).toEqual([
      ["a", "lead"],
      ["b", "lead"],
      ["d", "behind"],
    ]);
    expect(named("part")).toEqual([]);
  });

  it("fills only what grew by a tenth itself, and by more than the whole did", () => {
    const shrunk = group("all", 740, 1000);
    const full = (now: number, whole = shrunk) => grew(group("a", now, 1000), whole, "requests", "whole");
    expect([full(1000), full(1099), full(1100)]).toEqual([false, false, true]);
    // The whole grew by a fifth: as much isn't more.
    expect([full(1200, group("all", 1200, 1000)), full(1210, group("all", 1200, 1000))]).toEqual([false, true]);
    expect(grew(group("new", 5, 0), shrunk, "requests", "whole")).toBe(true);
    const unchanged = [group("a", 1000, 1000), group("b", 100, 1000)];
    expect([...tones(unchanged, shrunk, "requests", "whole")].map(([g, tone]) => [g.key, tone])).toEqual([["b", "behind"]]);
  });

  it("adds up several groups, with what they were before", () => {
    const both = together([group("a", 60, 20), group("b", 10, 40)], 2);
    expect(amount(both.sum, "requests")).toBe(84);
    expect(course(both.steps, "requests")).toEqual([70, 14]);
    expect(against(both, "requests", "whole")).toEqual({ kind: "changed", ratio: expect.closeTo(1 / 6) as number, by: 10 });
    expect(against(together([group("a", 60, null)], 2), "requests", "whole")).toEqual({ kind: "unknown" });
  });

  it("says what a request costs and uses, and shares of nothing are nothing", () => {
    const s = { ...sum(4, "0.02"), cache_read_tokens: 15, input_tokens: 5, cache_write_tokens: 0, output_tokens: 0 };
    expect([FACTS.unit(s), FACTS.each(s), FACTS.cache(s), FACTS.rate(s)]).toEqual([0.005, 5, 0.75, 0.25]);
    const none = { ...s, requests: 0, input_tokens: 0, cache_read_tokens: 0 };
    expect([FACTS.unit(none), FACTS.each(none), FACTS.cache(none), FACTS.rate(none)]).toEqual([null, null, null, null]);
  });

  it("names the one step that makes most of a rise, and none where the rise is spread", () => {
    const with_ = (requests: number[], was: number): SplitGroup => {
      const g = group(
        "a",
        requests.reduce((a, v) => a + v, 0),
        was,
      );
      return { ...g, steps: { ...g.steps, requests } };
    };
    const one = with_([10, 11, 9, 60, 10, 12, 10], 70);
    expect(standout(one, "requests", "whole", false)).toEqual({ step: 3, by: 50 });
    expect(standout(with_([20, 21, 19, 35, 20, 22, 20], 70), "requests", "whole", false)).toBeUndefined();
    expect(standout(with_([10, 11, 9, 60, 10, 12, 10], 200), "requests", "whole", false)).toBeUndefined();
    expect(standout(one, "requests", "part", false)).toBeUndefined();
    expect(standout(with_([10, 11, 9, 10, 10, 60], 20), "requests", "whole", true)).toBeUndefined();
  });

  it("names the two that made the difference, and none that went the other way", () => {
    const groups = [group("a", 60, 20), group("b", 10, 40), group("c", 45, 20), group("d", 21, 20), group("e", 64, 0)];
    const whole = group("all", 200, 100);
    expect(movers(groups, whole, "requests", "whole").map((m) => [m.group.key, m.by])).toEqual([
      ["e", 64],
      ["a", 40],
    ]);
    expect(movers(groups, whole, "requests", "none")).toEqual([]);
  });

  it("adds up costs too where every one is known, and none where one isn't", () => {
    const priced = (key: string, cost: string | null): SplitGroup => {
      const g = group(key, 10, 5);
      return { ...g, sum: sum(10, cost), steps: { ...g.steps, cost: cost && [cost, "0"] } as SplitGroup["steps"], steps_before: null };
    };
    const both = together([priced("a", "1.5"), priced("b", "2")], 2);
    expect(Number(both.sum.cost)).toBe(3.5);
    expect(both.steps.cost?.map(Number)).toEqual([3.5, 0]);
    expect(both.steps_before).toBeNull();
    const one = together([priced("a", "1.5"), priced("b", null)], 2);
    expect([one.sum.cost, one.steps.cost]).toEqual([null, null]);
  });

  it("is seen at a step, now or before, and as it was", () => {
    const g = { ...group("a", 60, 20), steps_before: { ...group("a", 5, 5).steps, cost: ["2", "3"] } };
    expect(seenAt(g, null, false, true)).toBe(g);
    expect(seenAt(g, null, true, false).sum.requests).toBe(20);
    expect(seenAt({ ...g, before: null }, null, true, false).sum.requests).toBe(0);
    const step = seenAt(g, 0, false, true);
    expect([step.sum.requests, step.before?.requests, step.before?.cost]).toEqual([60, 5, "2"]);
    // The step that runs has nothing to be held against.
    expect(seenAt(g, 1, false, true).before).toBeNull();
    expect(seenAt(g, 1, true, false).sum.requests).toBe(7);
    expect(seenAt({ ...g, steps_before: null }, 0, true, false).sum.requests).toBe(0);
  });

  it("knows the days it shows: of the period, of the time before as far as it is compared, and of each step", () => {
    const split = (over: object) =>
      ({
        step: "day",
        time_zone: "UTC",
        from: "2026-10-06",
        to: "2026-10-08",
        before_from: "2026-09-29",
        before_to: "2026-10-01",
        compared_until: "2026-10-08T00:00:00Z",
        steps: ["2026-10-06", "2026-10-07", "2026-10-08"],
        steps_before: ["2026-09-29", "2026-09-30", "2026-10-01"],
        ...over,
      }) as unknown as Split;
    const days = (over: object, at: number | null, before = false) => Object.values(daysShown(split(over), at, before));
    expect(days({}, null)).toEqual(["2026-10-06", "2026-10-08"]);
    expect(days({}, null, true)).toEqual(["2026-09-29", "2026-09-30"]);
    expect(days({ compared_until: null }, null, true)).toEqual(["2026-09-29", "2026-10-01"]);
    expect(days({}, 1)).toEqual(["2026-10-07", "2026-10-07"]);
    expect(days({}, 1, true)).toEqual(["2026-09-30", "2026-09-30"]);
    // Weeks and months end where the next begins, and none reaches out of the period.
    const weeks = { step: "week", steps: ["2026-10-05", "2026-10-12"], to: "2026-10-14" };
    expect(days(weeks, 0)).toEqual(["2026-10-06", "2026-10-11"]);
    expect(days(weeks, 1)).toEqual(["2026-10-12", "2026-10-14"]);
    expect(days(weeks, 9)).toEqual(["2026-10-06", "2026-10-14"]);
    expect(days({ step: "week", steps: ["2026-10-05", "2026-10-12"] }, 0)).toEqual(["2026-10-06", "2026-10-08"]);
  });

  it("lets no few failures stand out, and calls what is new and small neither", () => {
    const failing = (key: string, now: number, was: number): SplitGroup => ({
      ...group(key, 0, 0),
      compared: { ...sum(100), errors: now },
      before: { ...sum(100), errors: was },
    });
    const few = [failing("a", 9, 2), failing("b", 1, 0), failing("c", 0, 0)];
    expect(tones(few, failing("all", 10, 5), "errors", "whole").size).toBe(0);
    expect([...tones([failing("a", 60, 20), failing("b", 5, 5)], failing("all", 65, 50), "errors", "whole").values()]).toEqual(["lead"]);
  });

  it("has 0 beyond its values and an empty name without a key", () => {
    expect([nth([4], 0), nth([4], 1)]).toEqual([4, 0]);
    expect([keyOf(group("a", 1, 1)), keyOf({ ...group("a", 1, 1), key: null })]).toEqual(["a", ""]);
  });
});
