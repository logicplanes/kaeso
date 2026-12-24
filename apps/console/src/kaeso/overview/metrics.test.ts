import { describe, expect, it } from "vitest";
import { usageRow } from "~/test/fixtures/org";
import { moneyIn } from "~/format/currency";
import { changeSoFar, forecast, forecastFrom, formatShare, formatWith, METRICS, metricTotal, runningTotal } from "./metrics";
import { cellSpan } from "./spans";

describe("the month's spend forecast", () => {
  it("adds the month so far and projects the last seven days' pace, counting a day without a known cost as nothing", () => {
    const rows = [
      usageRow("2026-11-01", { cost: "7" }),
      usageRow("2026-11-02", { cost: "7" }),
      usageRow("2026-11-03"),
      usageRow("2026-11-04", { cost: "7" }),
      usageRow("2026-11-05", { cost: "7" }),
      usageRow("2026-11-06", { cost: "7" }),
      usageRow("2026-11-07", { cost: "7" }),
      usageRow("2026-11-08", { cost: "7" }),
      usageRow("2026-11-09", { cost: "1" }),
    ];
    expect(forecast(rows, "2026-10-27", "2026-11-09")).toEqual({ soFar: 50, projected: 49 + 6 * 22, month: "2026-11-01" });
  });

  it("has nothing to say when the range starts after the month began", () => {
    expect(forecast([usageRow("2026-11-09", { cost: "1" })], "2026-11-05", "2026-11-09")).toBeUndefined();
  });

  it("takes the pace from the seven days before today in the month's first week too", () => {
    const every = (from: string, to: string) => {
      const rows = [];
      for (let day = from; day <= to; day = new Date(Date.parse(`${day}T00:00:00Z`) + 86_400_000).toISOString().slice(0, 10))
        rows.push(usageRow(day, { cost: "10" }));
      return rows;
    };
    for (const [today, soFar] of [
      ["2026-11-01", 10],
      ["2026-11-02", 20],
      ["2026-11-03", 30],
      ["2026-11-07", 70],
      ["2026-11-08", 80],
      ["2026-11-20", 200],
    ] as const) {
      const from = forecastFrom(today);
      expect(forecast(every(from, today), from, today)).toEqual({ soFar, projected: 300, month: "2026-11-01" });
    }
    expect(forecastFrom("2026-11-03")).toBe("2026-10-27");
    expect(forecastFrom("2026-11-08")).toBe("2026-11-01");
    expect(forecastFrom("2026-11-20")).toBe("2026-11-01");
  });
});

describe("the cache hit", () => {
  it("is nothing without input tokens, and ranks by the tokens read from the cache", () => {
    expect(metricTotal("cache", [])).toBe(0);
    expect(METRICS.cache.rank(usageRow("2026-11-01", { cache_read_tokens: 400 }))).toBe(400);
  });
});

describe("a chart's formatter", () => {
  it("writes spend in the organization's currency and counts as numbers", () => {
    expect(formatWith("cost", moneyIn("EUR"))(12.4)).toBe("€12.40");
    expect(formatWith("requests", moneyIn("EUR"))(1200)).toBe("1,200");
  });
});

describe("a period up to today against the one before", () => {
  const days = (...requests: (number | undefined)[]) => requests.map((n) => ({ row: n === undefined ? undefined : usageRow("2026-11-01", { requests: n }) }));

  it("compares whole days only, day for day", () => {
    expect(changeSoFar("requests", days(10, 20, 1), days(10, 10, 900))).toBe(0.5);
  });

  it("says nothing without days on both sides, or where the days before were hardly used", () => {
    expect(changeSoFar("requests", days(undefined, undefined, 5), days(1, 1, 1))).toBeUndefined();
    expect(changeSoFar("requests", days(5, 5, 5), days(undefined, undefined, 9))).toBeUndefined();
    expect(changeSoFar("requests", days(500, 500, 1), days(1, 1, 1))).toBeUndefined();
  });

  it("gives a rate's change in points, and none that rounds to nothing", () => {
    const day = (requests: number, errors: number) => [{ row: usageRow("2026-11-01", { requests, errors }) }, { row: undefined }];
    expect(changeSoFar("errors", day(100, 3), day(100, 1))).toBeCloseTo(0.02);
    expect(changeSoFar("errors", day(100_000, 101), day(100_000, 100))).toBeUndefined();
  });
});

it("never rounds a share to nothing or to everything", () => {
  expect([0, 0.001, 0.5, 0.997, 1].map(formatShare)).toEqual(["0%", "<1%", "50%", ">99%", "100%"]);
});

it("adds up day by day", () => {
  expect(runningTotal([1, 2, 0, 4])).toEqual([1, 3, 3, 7]);
});

it("fills the last row of a glance, however many cells there are", () => {
  const spans = (n: number) => Array.from({ length: n }, (_, i) => Number(cellSpan(i, n).slice(-1)));
  expect([1, 2, 3, 4, 5].map(spans)).toEqual([[3], [1, 2], [1, 1, 1], [1, 1, 1, 3], [1, 1, 1, 1, 2]]);
});
