import { afterEach, describe, expect, it } from "vitest";
import { setFormatLocale } from "@logicplanes/kaeso-ui/format";
import { applyLanguage } from "~/test/language";
import { usageRow } from "~/test/fixtures/org";
import { moneyIn } from "~/format/currency";
import { changeSoFar, formatRate, formatShare, METRICS, metricTotal, rankedBy, without } from "./metrics";

describe("the cache hit", () => {
  it("is nothing without input tokens, and ranks by the tokens read from the cache", () => {
    expect(metricTotal("cache", [])).toBeNaN();
    expect(METRICS.cache.rank(usageRow("2026-11-01", { cache_read_tokens: 400 }))).toBe(400);
  });
});

describe("a rate", () => {
  it("has no value on a day without requests, where a count has zero", () => {
    const idle = usageRow("2026-11-01", { requests: 0, errors: 0, input_tokens: 0, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0 });
    for (const row of [undefined, idle]) {
      expect([METRICS.errors.of(row), METRICS.cache.of(row)]).toEqual([NaN, NaN]);
      expect([METRICS.requests.of(row), METRICS.tokens.of(row), METRICS.tools.of(row)]).toEqual([0, 0, 0]);
    }
    expect(METRICS.errors.of(usageRow("2026-11-01", { requests: 40, errors: 0 }))).toBe(0);
  });
});

describe("a row without today", () => {
  it("holds what the other days had, and never less than nothing", () => {
    const row = usageRow("proj_a", { requests: 120, errors: 6, input_tokens: 900, cost: "3.5", converted_cost: "3.5" });
    const today = usageRow("proj_a", { requests: 20, errors: 1, input_tokens: 1_000, cost: "0.5", converted_cost: "0.5" });
    expect(without(row, today)).toMatchObject({ requests: 100, errors: 5, input_tokens: 0 });
    expect(Number(without(row, today).converted_cost)).toBe(3);
    expect(without(row, undefined)).toBe(row);
  });

  it("keeps a cost that today has none of, and an unknown one unknown", () => {
    const row = usageRow("proj_a", { requests: 120, cost: "3.5", converted_cost: "3.5" });
    const unknown = usageRow("proj_a", { requests: 20, cost: null, converted_cost: null });
    expect(Number(without(row, unknown).converted_cost)).toBe(3.5);
    expect(without({ ...unknown, requests: 50 }, unknown)).toMatchObject({ requests: 30, converted_cost: null });
  });
});

describe("a period up to today against the one before", () => {
  const day = (requests: number, errors = 0, cost = "0") => ({ row: usageRow("2026-11-01", { requests, errors, cost }) });
  const none = { row: undefined };

  it("compares whole days only, day for day", () => {
    expect(changeSoFar("requests", [day(100), day(200), day(1)], [day(100), day(100), day(900)])).toBe(0.5);
  });

  it("needs a hundred requests in the days before, whatever the figure", () => {
    // One before and five now is no change of 400%, nor is one of two failed before a rate that fell by 49 points.
    for (const id of ["requests", "tokens", "cost", "errors", "cache"] as const) {
      const now = { row: usageRow("2026-11-01", { requests: 200, errors: 8, cost: "9", input_tokens: 80, cache_read_tokens: 60 }) };
      const then = (requests: number) => ({ row: usageRow("2026-11-01", { requests, errors: 1, cost: "3", input_tokens: 40, cache_read_tokens: 10 }) });
      expect(changeSoFar(id, [now, none], [then(99), none]), id).toBeUndefined();
      expect(changeSoFar(id, [now, none], [then(100), none]), id).toBeGreaterThan(0);
    }
    expect(changeSoFar("requests", [day(5), day(5), day(5)], [none, none, day(900)])).toBeUndefined();
  });

  it("says nothing where there is ten times as much now", () => {
    for (const id of ["requests", "cost", "errors"] as const)
      expect(changeSoFar(id, [day(1_000, 100, "9"), none], [day(100, 1, "3"), none]), id).toBeUndefined();
    expect(changeSoFar("requests", [day(999), none], [day(100), none])).toBeCloseTo(8.99);
    expect(changeSoFar("cost", [day(100, 0, "30"), none], [day(100, 0, "3"), none])).toBeUndefined();
  });

  it("says nothing of a cost after days that cost nothing", () => {
    expect(changeSoFar("cost", [day(200, 0, "5"), none], [day(100), none])).toBeUndefined();
  });

  it("needs a hundred requests now too for an error rate", () => {
    expect(changeSoFar("errors", [day(99, 9), none], [day(300, 3), none])).toBeUndefined();
    expect(changeSoFar("errors", [day(100, 9), none], [day(300, 3), none])).toBeCloseTo(0.08);
  });

  it("counts every day of a period that is over", () => {
    expect(changeSoFar("requests", [day(100), day(200)], [day(100), day(100)], false)).toBe(0.5);
  });

  it("shows a full stop, once there was enough to stop", () => {
    expect(changeSoFar("requests", [none, day(3)], [day(100), day(1)])).toBe(-1);
    expect(changeSoFar("cost", [none, none], [day(100, 0, "12"), none])).toBe(-1);
    expect(changeSoFar("errors", [none, none], [day(5_000, 50), none])).toBeUndefined();
    expect(changeSoFar("requests", [none, none], [day(99), none])).toBeUndefined();
  });

  it("gives a rate's change in points, and none that rounds to nothing", () => {
    expect(changeSoFar("errors", [day(100, 3), none], [day(100, 1), none])).toBeCloseTo(0.02);
    expect(changeSoFar("errors", [day(100_000, 101), none], [day(100_000, 100), none])).toBeUndefined();
    expect(changeSoFar("requests", [day(10_004), none], [day(10_000), none])).toBeUndefined();
    expect(changeSoFar("requests", [day(10_006), none], [day(10_000), none])).toBeCloseTo(0.0006);
  });
});

it("writes a rate that isn't nothing or everything as such", () => {
  expect([0, 0.0004, 0.0005, 0.5, 0.9996, 1].map(formatRate)).toEqual(["0%", "<0.1%", "0.1%", "50%", ">99.9%", "100%"]);
  expect(METRICS.cache.format(0.997, moneyIn("USD"))).toBe(">99%");
});

it("never rounds a share to nothing or to everything", () => {
  expect([0, 0.001, 0.5, 0.997, 1].map(formatShare)).toEqual(["0%", "<1%", "50%", ">99%", "100%"]);
});

describe("the title of a ranking", () => {
  afterEach(async () => {
    await applyLanguage("en");
    setFormatLocale("en");
  });
  it("names what is ranked and by what, in German with its noun's capital", async () => {
    expect([rankedBy("project", "cost"), rankedBy("model", "errors"), rankedBy("key", "requests")]).toEqual([
      "Projects by cost",
      "Models by failed requests",
      "Keys by requests",
    ]);
    await applyLanguage("de");
    setFormatLocale("de");
    expect(rankedBy("model", "cost")).toContain("Kosten");
  });
});

it("adds up tool calls as any other figure", () => {
  expect(metricTotal("tools", [usageRow("2026-11-01", { tool_calls: 3 }), usageRow("2026-11-02", { tool_calls: 4 })])).toBe(7);
  expect(metricTotal("errors", [usageRow("2026-11-01", { requests: 0, errors: 0 })])).toBeNaN();
});
