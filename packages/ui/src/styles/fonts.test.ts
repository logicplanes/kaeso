import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { font } from "@logicplanes/kaeso-tokens";

const css = readFileSync(join(__dirname, "fonts.css"), "utf8");
const faces = [...css.matchAll(/@font-face \{([\s\S]*?)\n\}/g)].map((m) => m[1] ?? "");
const of = (family: string) => faces.filter((face) => face.includes(`font-family: "${family}";`));
const number = (face: string, name: string) => Number(new RegExp(`${name}: ([\\d.]+)%`).exec(face)?.[1]);

function points(face: string): Set<number> {
  const range = /unicode-range:([\s\S]*?);/.exec(face)?.[1] ?? "";
  const all = new Set<number>();
  for (const [, from = "", to = from] of range.matchAll(/U\+([\dA-F]+)(?:-([\dA-F]+))?/g))
    for (let c = parseInt(from, 16); c <= parseInt(to, 16); c++) all.add(c);
  return all;
}

describe("the font text is drawn in until Inter arrives", () => {
  const arial = of("Inter Fallback");
  const roboto = of("Inter Fallback Roboto");
  const stand = [...arial, ...roboto];
  const capitals = (face: string) => points(face).has(0x41) && !points(face).has(0x61);

  it("comes right after Inter, so whoever has Inter never sees it, and before the device's own", () => {
    expect(font.sans.split(", ").slice(0, 5)).toEqual(['"Inter Variable"', "Inter", '"Inter Fallback"', '"Inter Fallback Roboto"', "ui-sans-serif"]);
  });

  it("is a font the device has, with nothing to download, for every weight", () => {
    const weights = (faces: string[]) => faces.map((face) => /font-weight: ([\d ]+);/.exec(face)?.[1]);
    for (const faces of [arial.filter((f) => !capitals(f)), arial.filter(capitals), roboto]) expect(weights(faces)).toEqual(["100 400", "500", "600 900"]);
    for (const face of arial) expect(face).toMatch(/src: local\("Arial[^"]*"\), local\("Liberation Sans[^"]*"\);/);
    for (const face of roboto) expect(face).toMatch(/src: (local\("Roboto (Medium|Bold)"\), )?local\("Roboto"\), local\("Roboto Regular"\);/);
    for (const face of stand) expect(face).not.toContain("url(");
  });

  it("draws Arial's capitals and its underscore smaller than its small letters, in a face that comes after theirs and so wins", () => {
    expect(arial.map(capitals)).toEqual([false, true, false, true, false, true]);
    for (const face of arial.filter(capitals)) {
      const letters = arial[arial.indexOf(face) - 1] ?? "";
      expect(number(face, "size-adjust")).toBeLessThan(number(letters, "size-adjust"));
      for (const c of "AZ_ÄÖÜ") expect(points(face).has(c.codePointAt(0) ?? 0), c).toBe(true);
    }
  });

  it("is as high as Inter at every weight, whatever its scale", () => {
    for (const face of stand) {
      const size = number(face, "size-adjust") / 100;
      expect(number(face, "ascent-override") * size).toBeCloseTo(96.875, 0);
      expect(number(face, "descent-override") * size).toBeCloseTo(24.12, 0);
    }
  });

  it("covers only characters Inter's files are loaded for, so other scripts keep the device's font", () => {
    const inter = new Set(of("Inter Variable").flatMap((face) => [...points(face)]));
    for (const face of stand) for (const c of points(face)) expect(inter.has(c), `U+${c.toString(16)}`).toBe(true);
  });
});
