import { describe, expect, it } from "vitest";
import { addDecimal, compareDecimal, decimalSeparators, groupDecimal, isDecimal, localizeDecimal, readDecimal, tidyDecimal } from "./decimal.js";

describe("decimal strings", () => {
  it("adds exactly, at the larger scale, across signs", () => {
    expect(addDecimal("0.1", "0.2")).toBe("0.3");
    expect(addDecimal("1.25", "-3")).toBe("-1.75");
    expect(addDecimal("", "0.005")).toBe("0.005");
    expect(addDecimal("007", "")).toBe("7");
    expect(addDecimal("-0.5", "0.5")).toBe("0.0");
    expect(addDecimal("abc", "2")).toBe("2");
  });

  it("compares two amounts", () => {
    expect(compareDecimal("10", "9.99")).toBe(1);
    expect(compareDecimal("9.99", "10")).toBe(-1);
    expect(compareDecimal("1.50", "1.5")).toBe(0);
    expect(compareDecimal("-2", "-3")).toBe(1);
  });

  it("knows what a decimal looks like while it is typed", () => {
    expect(isDecimal("-")).toBe(true);
    expect(isDecimal("12.")).toBe(true);
    expect(isDecimal("1e3")).toBe(false);
  });

  it("writes and reads each language's separators", () => {
    const de = decimalSeparators("de");
    expect(de).toEqual({ group: ".", decimal: "," });
    expect(decimalSeparators("en")).toEqual({ group: ",", decimal: "." });
    expect(groupDecimal("-1234567.5", de)).toBe("-1.234.567,5");
    expect(groupDecimal("1234")).toBe("1,234");
    expect(groupDecimal("abc")).toBe("abc");
    expect(groupDecimal(" ")).toBe(" ");
    expect(localizeDecimal("12.5", de)).toBe("12,5");
    expect(localizeDecimal("12.5")).toBe("12.5");
  });

  const en = decimalSeparators("en");
  const de = decimalSeparators("de");

  it.each([
    ["1250", "1250"],
    ["1,250", "1250"],
    ["1,250,", "1250"],
    ["1,250,000", "1250000"],
    ["1,250.50", "1250.50"],
    ["$1,250.50 ", "1250.50"],
    ["2.5", "2.5"],
    ["1.250", "1.250"],
    ["2,5", "2.5"],
    ["0,075", "0.075"],
    ["1250,75", "1250.75"],
    ["1.250,50", "1250.50"],
    ["1.250.000", "1250000"],
    ["1 250", "1250"],
    ["１２。５", "12.5"],
    ["−5", "-5"],
    ["1.", "1."],
    ["", ""],
  ])("reads %j in English as %j", (typed, value) => expect(readDecimal(typed, en)).toBe(value));

  it.each([
    ["1.250", "1250"],
    ["1.250,5", "1250.5"],
    ["2,5", "2.5"],
    ["2.50", "2.50"],
    ["0.075", "0.075"],
    ["1,250", "1.250"],
    ["1,250.50", "1250.50"],
  ])("reads %j in German as %j", (typed, value) => expect(readDecimal(typed, de)).toBe(value));

  it("reads the narrow space French parts thousands with", () => expect(readDecimal("1\u202f234,5", decimalSeparators("fr"))).toBe("1234.5"));

  it.each(["12a", "1e3", "1.2.", "1,2.5", "1.2,3,4", "1-2", "--1", "5 USD"])("takes %j for no number", (typed) => expect(readDecimal(typed, en)).toBeNull());

  it("tidies what is half typed", () => {
    expect(["1.", ".5", "007", "-", ".", "-0.50", "1250.00", ""].map(tidyDecimal)).toEqual(["1", "0.5", "7", "", "", "-0.50", "1250.00", ""]);
  });

  const typed = ["1.125", "1,125", "1.0625", "1,0625", "12.5000", "1.250,50", "1,250.50", "1 250", "0.125", "1,000,000"];
  it.each([
    ["English", en, undefined, ["1.125", "1125", "1.0625", "1.0625", "12.5000", "1250.50", "1250.50", "1250", "0.125", "1000000"]],
    ["German", de, undefined, ["1125", "1.125", "1.0625", "1.0625", "12.5000", "1250.50", "1250.50", "1250", "0.125", "1000000"]],
    ["English for a price", en, "decimal", ["1.125", "1.125", "1.0625", "1.0625", "12.5000", "1250.50", "1250.50", "1250", "0.125", "1000000"]],
    ["German for a price", de, "decimal", ["1.125", "1.125", "1.0625", "1.0625", "12.5000", "1250.50", "1250.50", "1250", "0.125", "1000000"]],
    ["English for a count", en, "group", ["1125", "1125", "1.0625", "1.0625", "12.5000", "1250.50", "1250.50", "1250", "0.125", "1000000"]],
    ["German for a count", de, "group", ["1125", "1125", "1.0625", "1.0625", "12.5000", "1250.50", "1250.50", "1250", "0.125", "1000000"]],
  ] as const)("reads a mark that stands alone by its language or by what the field holds: %s", (_, seps, alone, values) => {
    expect(typed.map((v) => readDecimal(v, seps, alone))).toEqual(values);
  });
});
