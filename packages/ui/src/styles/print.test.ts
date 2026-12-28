import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const css = readFileSync(join(__dirname, "kaeso.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** Every block whose head holds `needle`, with the heads of the blocks around it. */
function around(needle: string): string[][] {
  const found: string[][] = [];
  const open: string[] = [];
  let start = 0;
  for (const m of css.matchAll(/[{};]/g)) {
    if (m[0] === "{") {
      const head = css.slice(start, m.index).trim();
      if (head.includes(needle)) found.push([...open, head]);
      open.push(head);
    } else if (m[0] === "}") open.pop();
    start = m.index + 1;
  }
  return found;
}

describe("the library's styles on paper", () => {
  it.each(['[data-theme="dark"]', "prefers-color-scheme: dark"])("draws what is dark (%s) on a screen only", (dark) => {
    const places = around(dark);
    expect(places.length).toBeGreaterThan(0);
    expect(places.filter((heads) => !heads.includes("@media screen"))).toEqual([]);
  });
});
