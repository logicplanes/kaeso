import { afterEach, describe, expect, it, vi } from "vitest";
import {
  formatContext,
  formatDate,
  formatDuration,
  formatNumber,
  formatPercent,
  formatPrice,
  formatTokens,
  setFormatLocale,
  setFormatTimeZone,
} from "./index.js";

afterEach(() => setFormatLocale("en"));

describe("in other languages", () => {
  it("uses translated words and the language's dates", () => {
    setFormatLocale("de", { "format.minutes": "{min} Min.", "format.thousands": "{value}\u00a0Tsd." });
    expect(formatDuration(120_000)).toBe("2 Min.");
    expect(formatTokens(12_400)).toBe("12,4\u00a0Tsd.");
    expect(formatTokens(793_640)).toBe("793,6\u00a0Tsd.");
    expect(formatTokens(3_801)).toBe("3,8\u00a0Tsd.");
    expect(formatTokens(2_890_000)).toBe("2,89\u00a0Mio.");
    expect(formatTokens(999_999)).toBe("1\u00a0Mio.");
    expect(formatTokens(999_949)).toBe("999,9\u00a0Tsd.");
    expect(formatTokens(9_999)).toBe("10\u00a0Tsd.");
    expect(formatContext(131_072)).toBe("128K");
    expect(formatContext(8_000)).toBe("8K");
    expect(formatPrice("0.075")).toBe("0,075\u00a0$");
    setFormatLocale("zh-CN", { "format.thousands": "{value}千" });
    expect(formatTokens(3_801)).toBe("3.8千");
    expect(formatTokens(793_640)).toBe("79.4万");
    expect(formatTokens(9_999)).toBe("1万");
    expect(formatTokens(9_949)).toBe("9.95千");
    expect(formatTokens(999_999)).toBe("100万");
    setFormatLocale("de");
    expect(formatDate(Date.UTC(2026, 9, 15, 8, 5, 9), { time: true, seconds: true, utc: true })).toBe("15. Okt. 2026, 08:05:09 UTC");
  });
});

describe("formatTokens in every language", () => {
  it("keeps at least three significant digits, whatever unit the language counts in", () => {
    expect(formatTokens(101_700_000)).toBe("101.7M");
    expect(formatTokens(1_234_567)).toBe("1.23M");
    expect(formatTokens(18_420_000)).toBe("18.4M");
    setFormatLocale("de");
    expect(formatTokens(101_700_000)).toBe("101,7\u00a0Mio.");
    expect(formatTokens(1_234_567)).toBe("1,23\u00a0Mio.");
    setFormatLocale("zh-CN");
    expect(formatTokens(101_700_000)).toBe("1.02亿");
    expect(formatTokens(1_234_567)).toBe("123.5万");
    expect(formatTokens(18_420_000)).toBe("1842万");
    expect(formatTokens(15_000)).toBe("1.5万");
  });
});

const COMPACT_UNITS: Record<string, [string, number][]> = {
  en: [
    ["T", 1e12],
    ["B", 1e9],
    ["M", 1e6],
    ["K", 1e3],
  ],
  de: [
    ["Bio.", 1e12],
    ["Mrd.", 1e9],
    ["Mio.", 1e6],
  ],
  "zh-CN": [
    ["万亿", 1e12],
    ["亿", 1e8],
    ["万", 1e4],
  ],
};
function readCompact(locale: string, text: string): number {
  let rest = text.replace(/\u00a0/g, " ").trim();
  let unit = 1;
  for (const [suffix, value] of COMPACT_UNITS[locale]!) {
    if (!rest.endsWith(suffix)) continue;
    unit = value;
    rest = rest.slice(0, -suffix.length).trim();
    break;
  }
  return Number(locale === "de" ? rest.replace(/\./g, "").replace(",", ".") : rest.replace(/,/g, "")) * unit;
}

describe("compact token counts in every language", () => {
  it.each([
    ["en", "103M", "1.03B", "100.3M"],
    ["de", "103\u00a0Mio.", "1,03\u00a0Mrd.", "100,3\u00a0Mio."],
    ["zh-CN", "1.03亿", "10.3亿", "1亿"],
  ])("%s: writes 103 million as %s, to three significant digits", (locale, million, billion, close) => {
    setFormatLocale(locale);
    expect(formatTokens(103_000_000)).toBe(million);
    expect(formatTokens(1_034_000_000)).toBe(billion);
    expect(formatTokens(100_300_000)).toBe(close);
  });
  it.each(["en", "de", "zh-CN"])("%s: is within half a percent of the count, from thousands to trillions", (locale) => {
    setFormatLocale(locale);
    const misses: string[] = [];
    for (let exponent = 3; exponent <= 13; exponent++) {
      for (let mantissa = 1; mantissa < 10; mantissa += 0.0173) {
        const count = Math.round(mantissa * 10 ** exponent);
        const shown = formatTokens(count);
        if (Math.abs(readCompact(locale, shown) - count) / count > 0.005) misses.push(`${count} → ${shown}`);
      }
    }
    expect(misses).toEqual([]);
  });
});

describe("formatters made once", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    setFormatTimeZone(undefined);
  });

  it("format a table's worth of numbers with one Intl formatter per language and options", () => {
    const made = vi.spyOn(Intl, "NumberFormat");
    const cells = Array.from({ length: 1000 }, (_, i) => i * 1234.5678);
    const written = cells.map((n) => `${formatNumber(n)} ${formatPercent(n / 1e6)} ${formatTokens(n)}`);
    expect(written[1]).toBe("1,234.57 0.1% 1.23K");
    expect(written[999]).toBe("1,233,333.23 123.3% 1.23M");
    setFormatLocale("de");
    expect(formatNumber(1234.5)).toBe("1.234,5");
    expect(made.mock.calls.length).toBeLessThanOrEqual(6);
  });
});
