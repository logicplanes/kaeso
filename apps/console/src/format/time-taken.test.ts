import { describe, expect, it } from "vitest";
import { applyLanguage } from "~/test/language";
import { timeTaken } from "./time-taken";

describe("timeTaken", () => {
  it("has one decimal for every second under a minute, so that a column's figures stand under each other", () => {
    expect([1000, 1054, 9000, 9240, 12_060, 59_900].map(timeTaken)).toEqual(["1.0 s", "1.1 s", "9.0 s", "9.2 s", "12.1 s", "59.9 s"]);
  });
  it("stays in milliseconds under a second and in whole seconds from a minute on", () => {
    expect([0, 445, 999.7, 59_960, 65_000, 120_000].map(timeTaken)).toEqual(["0 ms", "445 ms", "1.0 s", "1 min", "1 min 5 s", "2 min"]);
  });
  it("writes the decimal as the language does", async () => {
    await applyLanguage("de");
    expect(timeTaken(9000)).toBe("9,0 s");
  });
});
