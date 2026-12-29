import { describe, expect, it } from "vitest";
import { lengthOf, smallWords } from "./lengths";

const words = (figure: string, usually = "usually 12") => [
  { figure, lines: ["cost today", usually] },
  { figure: "100", lines: ["failed today", "usually 12"] },
];

describe("the small dials' words", () => {
  it("have the ring beside them for as long as that keeps 76px, by the longer of both figures", () => {
    // The room in a tile of a board of 921, 844 and 1100 pixels.
    expect(smallWords(186, words("$4.66"))).toEqual({ over: false, size: 28 });
    expect(smallWords(167, words("$132.34"))).toEqual({ over: true, size: 28 });
    expect(smallWords(231, words("$132.34"))).toEqual({ over: false, size: 28 });
  });

  it("have a smaller figure where it would leave the tile", () => {
    for (const figure of ["$132.34", "$1,234.56", "1.234,56 $", "$123,456.78"]) {
      const { over, size } = smallWords(96, words(figure));
      expect([over, size < 28, size >= 12]).toEqual([true, true, true]);
    }
  });

  it("count a Chinese character as two others", () => {
    expect(lengthOf("预计")).toBe(lengthOf("four"));
    expect(lengthOf()).toBe(0);
  });
});
