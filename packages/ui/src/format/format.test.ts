import { describe, expect, it } from "vitest";
import { formatContext, formatDuration, formatPercent, formatPrice, formatRelative, formatTokens } from "./index.js";
import { describeInTimeZone } from "../../test/time-zone.js";

describe("other formatters", () => {
  it("formats tokens, durations and percentages", () => {
    expect(formatTokens(18_420_000)).toBe("18.4M");
    expect(formatDuration(840)).toBe("840 ms");
    expect(formatDuration(2400)).toBe("2.4 s");
    expect(formatPercent(0.4567, 0)).toBe("46%");
  });
  describeInTimeZone("America/Los_Angeles", () => {
    it("names an older day in the viewer's zone, or in UTC when asked", () => {
      const now = "2026-10-15T09:00:00Z";
      expect(formatRelative("2026-10-02T03:30:00Z", now)).toBe("1 Oct");
      expect(formatRelative("2026-10-02T03:30:00Z", now, { utc: true })).toBe("2 Oct");
    });
  });
});

describe("token, context and price formats", () => {
  it("name context sizes as models do", () => {
    expect(formatContext(131_072)).toBe("128K");
    expect(formatContext(1_048_576)).toBe("1M");
    expect(formatContext(200_000)).toBe("200K");
    expect(formatContext(1_000_000)).toBe("1M");
    expect(formatContext(8_000)).toBe("8K");
    expect(formatContext(32_768)).toBe("32K");
    expect(formatContext(128_000)).toBe("128K");
    expect(formatContext(8_192)).toBe("8K");
    expect(formatContext(1_500)).toBe("1.5K");
    expect(formatContext(512)).toBe("512");
  });
  it("write prices exactly, with at least two decimals", () => {
    expect(formatPrice("0.075")).toBe("$0.075");
    expect(formatPrice("4")).toBe("$4.00");
    expect(formatPrice("20.000000")).toBe("$20.00");
    expect(formatPrice("1.25")).toBe("$1.25");
    expect(formatPrice("0.0000375")).toBe("$0.000038");
  });
  it("keep tokens short in English", () => {
    expect(formatTokens(793_640)).toBe("793.6K");
    expect(formatTokens(131_072)).toBe("131.1K");
    expect(formatTokens(9_999)).toBe("10K");
    expect(formatTokens(999_999)).toBe("1M");
    expect(formatTokens(999_949)).toBe("999.9K");
  });
});
