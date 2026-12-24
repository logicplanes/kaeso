import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { barLabels, barSpans } from "./volume-labels";

const HOUR = 3_600_000;
const bars = (from: string, size: number, n: number) => ({
  size,
  buckets: Array.from({ length: n }, (_, i) => ({ start: Date.parse(from) + i * size, end: Date.parse(from) + (i + 1) * size, requests: 1, errors: 0 })),
});

describe("the words under the request chart's bars", () => {
  beforeEach(() => setFormatTimeZone("UTC"));
  afterEach(() => setFormatTimeZone(undefined));

  it("names a day once over a week of four-hour bars, under its first bar", () => {
    const labels = barLabels(bars("2026-10-08T00:00:00Z", 4 * HOUR, 7 * 6));
    expect(labels.slice(0, 7)).toEqual(["8 Oct", "", "", "", "", "", "9 Oct"]);
    expect(labels.filter(Boolean)).toHaveLength(7);
  });

  it("names the hour within two days, and the day where a bar is a day", () => {
    expect(barLabels(bars("2026-10-08T00:00:00Z", HOUR, 24)).slice(0, 2)).toEqual(["00:00", "01:00"]);
    expect(barLabels(bars("2026-10-08T00:00:00Z", 24 * HOUR, 30)).slice(0, 2)).toEqual(["8 Oct", "9 Oct"]);
  });

  it("says what a bar covers, with the day at its end only where that may be another", () => {
    expect(barSpans(bars("2026-10-08T04:00:00Z", 4 * HOUR, 1))).toEqual([expect.stringMatching(/8 Oct.*04:00 – 08:00$/)]);
    expect(barSpans(bars("2026-10-08T00:00:00Z", 24 * HOUR, 1))).toEqual([expect.stringMatching(/8 Oct.*00:00 – 9 Oct.*00:00$/)]);
  });
});
