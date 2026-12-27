import { describe, expect, it } from "vitest";
import { formatISODate } from "../../format/index.js";
import { parseDay } from "./parse-day.js";

const day = (text: string, locale = "en") => {
  const d = parseDay(text, locale);
  return d && formatISODate(d);
};

describe("a typed or pasted day", () => {
  it.each([
    "2026-10-12",
    " 2026-10-12 ",
    "20261012",
    "2026/10/12",
    "2026.10.12",
    "12.10.2026",
    "12. 10. 2026",
    "12 Oct 2026",
    "Oct 12, 2026",
    "12th October 2026",
  ])("is read from %j", (text) => expect(day(text)).toBe("2026-10-12"));

  it("is read in the page's language, and in English everywhere", () => {
    expect(day("12. März 2026", "de")).toBe("2026-03-12");
    expect(day("12. Mär. 2026", "de")).toBe("2026-03-12");
    expect(day("12. Marz 2026", "de")).toBe("2026-03-12");
    expect(day("12 Oct 2026", "de")).toBe("2026-10-12");
    expect(day("2026年10月12日", "zh-CN")).toBe("2026-10-12");
  });

  it("is never guessed: a date that is another one elsewhere is none", () => {
    expect(day("10/12/2026")).toBeNull();
    expect(day("25/12/2026")).toBe("2026-12-25");
    expect(day("12/25/2026")).toBe("2026-12-25");
    expect(day("10/10/2026")).toBe("2026-10-10");
  });

  it.each(["", "soon", "12 Oct", "12.10.26", "2026-02-30", "31.02.2026", "12 Foo 2026", "2026-1", "123456789"])("isn't found in %j", (text) =>
    expect(day(text)).toBeNull(),
  );
});
