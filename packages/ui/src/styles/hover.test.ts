import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const css = readFileSync(join(__dirname, "kaeso.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, (c) => " ".repeat(c.length));

interface Use {
  selector: string;
  at: number;
  blocks: string[];
}

function uses(needle: string): Use[] {
  const found: Use[] = [];
  const stack: string[] = [];
  let start = 0;
  for (let i = 0; i < css.length; i++) {
    const c = css[i];
    if (c === "{") {
      const prelude = css.slice(start, i).trim();
      if (prelude.includes(needle)) found.push({ selector: prelude, at: i, blocks: [...stack] });
      stack.push(prelude);
      start = i + 1;
    } else if (c === "}") {
      stack.pop();
      start = i + 1;
    } else if (c === ";") {
      start = i + 1;
    }
  }
  return found;
}

function insideWhere(selector: string, index: number): boolean {
  let depth = 0;
  for (let j = index - 1; j >= 0; j--) {
    const c = selector[j];
    if (c === ")") depth++;
    else if (c === "(") {
      if (depth > 0) depth--;
      else if (selector.slice(0, j).endsWith(":where")) return true;
    } else if (c === "," && depth === 0) return false;
  }
  return false;
}

function each(selector: string, needle: string) {
  const at: number[] = [];
  for (let i = selector.indexOf(needle); i >= 0; i = selector.indexOf(needle, i + 1)) at.push(i);
  return at;
}

describe("hover in the library's styles", () => {
  const hovers = uses(":hover");
  const forced = uses('[data-force~="hover"]');

  it("finds the rules it checks", () => {
    expect(hovers.length).toBeGreaterThan(15);
    expect(forced.length).toBeGreaterThan(15);
  });

  it("adds no specificity, so a state on the same control (open, pressed, checked, selected, invalid) always wins over it", () => {
    const loud = [
      ...hovers.flatMap((u) => each(u.selector, ":hover").map((i) => [u, i] as const)),
      ...forced.flatMap((u) => each(u.selector, '[data-force~="hover"]').map((i) => [u, i] as const)),
    ]
      .filter(([u, i]) => !insideWhere(u.selector, i))
      .map(([u]) => u.selector);
    expect(loud).toEqual([]);
  });

  it("only applies where a fine pointer can hover, so a tap never leaves one behind", () => {
    const anywhere = hovers.filter((u) => !u.blocks.some((b) => b === "@media (hover: hover) and (pointer: fine)")).map((u) => u.selector);
    expect(anywhere).toEqual([]);
  });
});
