import { describe, expect, it } from "vitest";
import { ORG_SPLITS, PROJECT_SPLITS } from "./address";
import { beforeName, changeText, everyName, stepNames } from "./words";

describe("a change in words", () => {
  it("has a sign only where it reads as a change", () => {
    expect([0, 0.0002, -0.0002, 0.0005, -0.0006, 0.099, 0.16, -0.5, 16].map(changeText)).toEqual([
      "0%",
      "0%",
      "0%",
      "+0.1%",
      "−0.1%",
      "+9.9%",
      "+16%",
      "−50%",
      "17×",
    ]);
  });
});

describe("the way back to everything", () => {
  it("names each split", () => {
    const all = new Set([...ORG_SPLITS.first, ...ORG_SPLITS.more, ...PROJECT_SPLITS.first, ...PROJECT_SPLITS.more, "error_kind" as const]);
    const names = [...all].map(everyName);
    expect(names.every((name) => /^All /.test(name))).toBe(true);
    expect(new Set(names).size).toBe(all.size);
  });
});

describe("the time before", () => {
  const at = (step: "hour" | "day" | "week" | "month", before_from: string, from: string) => beforeName({ step, before_from, from });
  it("is said in weeks, a year of whole weeks as a year, and by month in months or years", () => {
    expect(at("day", "2026-10-01", "2026-10-08")).toBe("a week earlier");
    expect(at("day", "2026-09-03", "2026-10-08")).toBe("five weeks earlier");
    expect(at("week", "2025-10-09", "2026-10-15")).toBe("a year earlier");
    expect(at("month", "2024-10-01", "2026-10-01")).toBe("two years earlier");
    expect(at("month", "2025-04-01", "2026-10-01")).toBe("18 months earlier");
  });
});

describe("the steps of a period", () => {
  it("are all named while they are few, and over a longer time only where a month begins, January with its year", () => {
    expect(stepNames({ step: "hour", time_zone: "UTC" }, ["2026-10-15T09:00:00Z"])).toEqual([{ label: "09:00", name: "15 Oct 2026, 09:00", opens: false }]);
    expect(stepNames({ step: "day", time_zone: "UTC" }, ["2026-10-14", "2026-10-15"]).every((s) => s.label)).toBe(true);
    const weeks = stepNames({ step: "week", time_zone: "UTC" }, ["2026-12-14", "2026-12-21", "2026-12-28", "2027-01-04", "2027-01-11"]);
    expect(weeks.map((s) => s.label)).toEqual(["", "", "", expect.stringContaining("2027"), ""]);
    expect(weeks.map((s) => s.opens)).toEqual([false, false, false, true, false]);
    expect(stepNames({ step: "week", time_zone: "UTC" }, ["2026-11-02"])[0]?.label).not.toBe("");
  });
});
