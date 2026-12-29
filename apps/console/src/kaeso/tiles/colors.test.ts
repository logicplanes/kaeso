import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const read = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8");
const own = read("./tiles.css");
const tokens = read("../../../../../packages/tokens/dist/tokens.css");

/** A token by day and by night, as the library's stylesheet has it first and then again for dark. */
const token = (name: string) => [...tokens.matchAll(new RegExp(`--k-${name}: (#[0-9a-f]{6});`, "g"))].map((m) => m[1] ?? "");
const colorsIn = (utility: string) => {
  const block = own.slice(own.indexOf(`@utility ${utility} {`));
  return (name: string) => [...block.matchAll(new RegExp(`--tile-${name}: (#[0-9a-f]{6});`, "g"))].slice(0, 2).map((m) => m[1] ?? "");
};
function light(hex: string): number {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
const ratio = (a = "", b = "") => (Math.max(light(a), light(b)) + 0.05) / (Math.min(light(a), light(b)) + 0.05);

describe.each(["tiles-blue", "tiles-red"])("%s", (utility) => {
  it.each([
    ["by day", 0],
    ["by night", 1],
  ] as const)("keeps lines at 3:1 and the words where it is full at 4.5:1 %s", (_, i) => {
    const of = colorsIn(utility);
    expect(ratio(of("line")[i], of("area")[i]), "line on its area").toBeGreaterThanOrEqual(3);
    expect(ratio(of("line")[i], token("fill-2")[i]), "line on a tile").toBeGreaterThanOrEqual(3);
    expect(ratio(of("on-full")[i], of("full")[i]), "line where it is full").toBeGreaterThanOrEqual(3);
    expect(ratio(token("text")[i], of("full")[i]), "words where it is full").toBeGreaterThanOrEqual(4.5);
  });
});
