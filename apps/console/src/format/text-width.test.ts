import { afterEach, describe, expect, it, vi } from "vitest";
import { cellWidth, figureWidth, headerWidth, textWidth } from "./text-width";

describe("textWidth", () => {
  it("gives Chinese, Korean and full-width characters a full em and Latin letters about half of one", () => {
    expect(textWidth("Profile changed")).toBeCloseTo(15 * 7.4);
    expect(textWidth("资料已更改")).toBe(70);
    expect(textWidth("프로필")).toBe(42);
    expect(textWidth("ＡＢ")).toBe(28);
  });
});

describe("textWidth in a browser", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.resetModules();
  });

  it("estimates even where a canvas could measure, so a width doesn't change when the web font arrives", async () => {
    vi.stubGlobal(
      "OffscreenCanvas",
      class {
        getContext() {
          return { font: "", measureText: (text: string) => ({ width: text.length * 5 }) };
        }
      },
    );
    vi.resetModules();
    const browser = await import("./text-width");
    expect(browser.textWidth("Key created")).toBeCloseTo(11 * 7.4);
  });
});

describe("headerWidth", () => {
  it("fits a sortable header with its arrow and the cell's padding, on the 8px grid", () => {
    expect(headerWidth("Requests", 88)).toBe(96);
    expect(headerWidth("Cache-Trefferquote", 88)).toBe(160);
    expect(headerWidth("请求", 88)).toBe(88);
  });

  it("leaves room for the 14px sort arrow and its 4px gap, so a header that fills its column to the pixel isn't cut", () => {
    // "缓存命中" is 48px at 12px; with the arrow, its gap and the cell's padding it needs 90px, more than the 88px minimum.
    expect(headerWidth("缓存命中", 88)).toBe(96);
  });
});

describe("cellWidth", () => {
  it("fits the longest label with the cell's padding, on the 8px grid", () => {
    expect(cellWidth(["Profile changed", "Service account created"], { min: 152, max: 320 })).toBe(200);
  });

  it("counts tabular figures at the widest digit, so a time with a two-digit day and hour isn't cut", () => {
    expect(cellWidth(["28 Nov at 23:58"], { min: 0, max: 320 })).toBe(136);
    expect(cellWidth(["28 Nov at 23:58"], { min: 0, max: 320, tabular: true })).toBe(152);
    expect(cellWidth(["9月28日 23:58"], { min: 0, max: 320, tabular: true })).toBe(136);
  });

  it("stays within its bounds", () => {
    expect(cellWidth(["Kaeso set up"], { min: 152, max: 320 })).toBe(152);
    expect(cellWidth(["x".repeat(80)], { min: 152, max: 264 })).toBe(264);
    expect(cellWidth([], { min: 152, max: 264 })).toBe(152);
  });

  it("gives a column of figures what its head or its widest figure needs, and no more", () => {
    // The widths a browser draws: "Change" 44.1px, "95. Perzentil" 73px, "+3.8%" 45px, "$0.000055" 76px.
    expect(figureWidth("Change", [], 0)).toBe(70);
    expect(figureWidth("95. Perzentil", ["25,5 s"], 0)).toBe(104);
    expect(figureWidth("Cost", ["+3.8%"], 0)).toBe(70);
    expect(figureWidth("Cost", ["$0.000055"], 0)).toBe(101);
    expect(figureWidth("费用", ["1.42亿"], 56)).toBe(70);
    expect(figureWidth("Cost", [], 56)).toBe(56);
  });
});
