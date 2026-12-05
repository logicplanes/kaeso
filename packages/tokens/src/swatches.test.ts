import { describe, expect, it } from "vitest";
import { swatches } from "./tokens.js";

type Rgb = [number, number, number];

const linear = (hex: string): Rgb =>
  [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as Rgb;

// Machado, Oliveira and Fernandes (2009), severity 1: how people with no L, M or S cones see a colour.
const VISION: Record<string, number[][] | null> = {
  typical: null,
  protanopia: [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  deuteranopia: [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.01182, 0.04294, 0.968881],
  ],
  tritanopia: [
    [1.255528, -0.076749, -0.178779],
    [-0.078411, 0.930809, 0.147602],
    [0.004733, 0.691367, 0.3039],
  ],
};

const seen = (rgb: Rgb, m: number[][] | null): Rgb =>
  m ? (m.map((row) => Math.min(1, Math.max(0, row[0]! * rgb[0] + row[1]! * rgb[1] + row[2]! * rgb[2]))) as Rgb) : rgb;

function oklab([r, g, b]: Rgb): Rgb {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

// The least OKLab distance (x100) between two swatches in either mode, for typical vision or every kind of colour vision.
function apart(a: (typeof swatches)[number], b: (typeof swatches)[number], kinds = Object.values(VISION)): number {
  let least = Infinity;
  for (const mode of ["light", "dark"] as const) {
    for (const m of kinds) {
      const [x, y] = [oklab(seen(linear(a[mode]), m)), oklab(seen(linear(b[mode]), m))];
      least = Math.min(least, 100 * Math.hypot(x[0] - y[0], x[1] - y[1], x[2] - y[2]));
    }
  }
  return least;
}

describe("swatches", () => {
  it("are ten, each its own colour", () => {
    expect(swatches).toHaveLength(10);
    expect(new Set(swatches.flatMap((s) => [s.light, s.dark])).size).toBe(20);
  });

  it("keep the first four apart for every kind of colour vision, and the first five nearly as far", () => {
    for (const [count, least] of [
      [4, 10],
      [5, 6],
    ] as const) {
      const first = swatches.slice(0, count);
      for (const [i, a] of first.entries()) for (const b of first.slice(i + 1)) expect(apart(a, b), `${a.name} and ${b.name}`).toBeGreaterThanOrEqual(least);
    }
  });

  it("keep every swatch apart from the next, as projects get them in turn, for every kind of colour vision", () => {
    for (const [i, a] of swatches.entries()) {
      const b = swatches[(i + 1) % swatches.length]!;
      expect(apart(a, b), `${a.name} and ${b.name}`).toBeGreaterThanOrEqual(10);
    }
  });

  it("keep all ten apart for typical vision", () => {
    for (const [i, a] of swatches.entries())
      for (const b of swatches.slice(i + 1)) expect(apart(a, b, [null]), `${a.name} and ${b.name}`).toBeGreaterThanOrEqual(5);
  });
});
