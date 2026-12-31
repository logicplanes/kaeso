import { QueryClient } from "@tanstack/react-query";
import { setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { on, page, requests } from "~/test/network";
import { bucketSize, logVolumeQuery, volumeFilter } from "./log-volume";
import type { LogFilters } from "./logs";

const TIMELINE = "orgs/:org/projects/:project/usage/timeline";
const HOUR = 3_600_000;
const NOW = "2026-10-15T12:34:00.000Z";

const load = (filters: LogFilters) => new QueryClient({ defaultOptions: { queries: { retry: false } } }).fetchQuery(logVolumeQuery("org_1", "proj_1", filters));

describe("volumeFilter", () => {
  it("follows the filters the counts take, and gives up on any other", () => {
    expect(volumeFilter({ range: "7d", key: "key_web", member: "sa:sa_1", failed: true })).toEqual({
      key: "key_web",
      member: "service_account:sa_1",
      failed: true,
    });
    expect(volumeFilter({ provider: "openai", model: "gpt-5" })).toEqual({ model: "openai/gpt-5" });
    expect(volumeFilter({ provider: "openai" })).toEqual({ provider: "openai" });
    expect(volumeFilter({ source_id: "src_1" })).toEqual({ source: "src_1" });
    expect(volumeFilter({ model: "gpt-5" })).toEqual({ model: "gpt-5" });
    expect(volumeFilter({ model: "openai/gpt-5" })).toBeNull();
    expect(volumeFilter({ status: 429 })).toBeNull();
    expect(volumeFilter({ failed: true, error: "rate_limited" })).toBeNull();
  });
});

describe("bucketSize", () => {
  it("keeps a chart readable at every range", () => {
    expect([1, 24, 7 * 24, 30 * 24].map((h) => bucketSize(0, h * HOUR) / HOUR)).toEqual([1 / 30, 1, 4, 24]);
  });
});

describe("logVolumeQuery", () => {
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(NOW);
  });
  afterEach(() => vi.useRealTimers());

  it("counts each hour in its own bar, up to the hour still running", async () => {
    setFormatTimeZone("UTC");
    onTestFinished(() => setFormatTimeZone(undefined));
    const at = (start: string, count: number, errors: number) => ({ start, requests: count, errors });
    on("GET", TIMELINE, page([at("2026-10-14T12:00:00Z", 3, 0), at("2026-10-15T11:00:00Z", 5, 2), at("2026-10-15T12:00:00Z", 1, 0)]));
    const volume = await load({ range: "24h" });
    expect(volume).toMatchObject({ requests: 9, errors: 2, size: HOUR });
    expect(volume?.buckets).toHaveLength(25);
    expect(volume?.buckets[0]).toMatchObject({ start: Date.parse("2026-10-14T12:00:00Z"), requests: 3 });
    expect(volume?.buckets.at(-2)).toMatchObject({ requests: 5, errors: 2 });
    expect(volume?.buckets.at(-1)).toMatchObject({ start: Date.parse("2026-10-15T12:00:00Z"), requests: 1 });
    expect(requests("GET", TIMELINE).at(-1)?.query.get("step")).toBe("hour");
  });

  it("starts a week's bars at midnight, four hours each, in the zone the list is read in", async () => {
    on(
      "GET",
      TIMELINE,
      page([
        { start: "2026-10-15T05:00:00Z", requests: 2, errors: 1 },
        { start: "2026-12-01T00:00:00Z", requests: 9, errors: 9 },
      ]),
    );
    setFormatTimeZone("Europe/Berlin");
    const volume = await load({ range: "7d" });
    expect(volume).toMatchObject({ requests: 2, errors: 1, size: 4 * HOUR });
    expect(volume?.buckets.find((b) => b.requests)).toMatchObject({ start: Date.parse("2026-10-15T02:00:00Z") });
  });

  it.each([
    ["the day clocks go back", "2026-10-27T12:00:00Z", "2026-10-25T22:30:00Z"],
    ["the day clocks go forward", "2026-03-31T12:00:00Z", "2026-03-29T21:30:00Z"],
  ])("starts every bar's day at its own midnight across %s", async (_, now, lateThatDay) => {
    setFormatTimeZone("Europe/Berlin");
    onTestFinished(() => setFormatTimeZone(undefined));
    vi.setSystemTime(now);
    on("GET", TIMELINE, page([{ start: lateThatDay, requests: 4, errors: 1 }]));
    const clock = (at: number) => new Date(at).toLocaleTimeString("en-GB", { timeZone: "Europe/Berlin", hour: "2-digit", minute: "2-digit" });
    const month = await load({ range: "30d" });
    expect(new Set(month?.buckets.map((b) => clock(b.start)))).toEqual(new Set(["00:00"]));
    const late = Date.parse(lateThatDay);
    expect(month?.buckets.find((b) => b.requests)).toSatisfy((b: { start: number; end: number }) => b.start <= late && late < b.end);
    const week = await load({ range: "7d" });
    expect(week?.buckets.filter((b) => clock(b.start) === "00:00").length).toBeGreaterThanOrEqual(7);
    expect(week?.buckets.every((b, i, all) => i === 0 || all[i - 1]?.end === b.start)).toBe(true);
  });

  it.each([
    ["Asia/Kolkata", "18:30"],
    ["Asia/Kathmandu", "18:15"],
    ["Asia/Tokyo", "15:00"],
  ])("counts what came around midnight on its own day, in %s", async (zone, midnight) => {
    setFormatTimeZone(zone);
    onTestFinished(() => setFormatTimeZone(undefined));
    const start = Date.parse(`2026-10-13T${midnight}:00Z`);
    const hour = (at: number, count: number) => ({ start: new Date(at).toISOString(), requests: count, errors: 0 });
    // The last hour of one day and the first of the next, as the gateway counts them on the clocks of the zone.
    on("GET", TIMELINE, page([hour(start - HOUR, 3), hour(start, 4)]));
    for (const [range, size] of [
      ["30d", 24 * HOUR],
      ["7d", 4 * HOUR],
    ] as const) {
      const volume = await load({ range });
      expect(volume?.buckets.filter((b) => b.requests)).toEqual([
        { start: start - size, end: start, requests: 3, errors: 0 },
        { start, end: start + size, requests: 4, errors: 0 },
      ]);
    }
    expect(requests("GET", TIMELINE).at(-1)?.query.get("time_zone")).toBe("instance");
    on("GET", TIMELINE, page([hour(start, 4)]));
    const day = await load({ from: "2026-10-14", to: "2026-10-14" });
    expect(day?.buckets).toHaveLength(24);
    expect(day?.buckets[0]).toMatchObject({ start, end: start + HOUR, requests: 4 });
  });

  it("knows a range ending today is still filling, and one ending yesterday isn't", async () => {
    on("GET", TIMELINE, page([]));
    expect(await load({ from: "2026-10-12", to: "2026-10-15" })).toMatchObject({ ongoing: true });
    expect(await load({ from: "2026-10-12", to: "2026-10-14" })).toMatchObject({ ongoing: false });
  });

  it("asks for nothing the counts can't answer", async () => {
    const before = requests("GET", TIMELINE).length;
    expect(await load({ status: 500 })).toBeNull();
    expect(await load({ from: "2026-01-01", to: "2026-06-30", range: "24h" })).toBeNull();
    expect(requests("GET", TIMELINE)).toHaveLength(before);
  });
});
