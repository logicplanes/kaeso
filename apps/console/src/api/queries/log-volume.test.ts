import { QueryClient } from "@tanstack/react-query";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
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
    expect(volumeFilter({ model: "gpt-5" })).toBeNull();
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
    for (const zone of [{}, { utc: true }]) {
      const volume = await load({ range: "7d", ...zone });
      expect(volume).toMatchObject({ requests: 2, errors: 1, size: 4 * HOUR });
      expect(volume?.buckets.find((b) => b.requests)).toMatchObject({ start: Date.parse("2026-10-15T04:00:00Z") });
    }
  });

  it("asks for nothing the counts can't answer", async () => {
    const before = requests("GET", TIMELINE).length;
    expect(await load({ status: 500 })).toBeNull();
    expect(await load({ from: "2026-01-01", to: "2026-06-30", range: "24h" })).toBeNull();
    expect(requests("GET", TIMELINE)).toHaveLength(before);
  });
});
