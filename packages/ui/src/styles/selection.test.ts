import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

const css = readFileSync(join(__dirname, "kaeso.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, (c) => " ".repeat(c.length));

interface Rule {
  selector: string;
  layers: string[];
  body: string;
}

function rules(needle: string): Rule[] {
  const found: Rule[] = [];
  const stack: { prelude: string; at: number }[] = [];
  let start = 0;
  for (let i = 0; i < css.length; i++) {
    const c = css[i];
    if (c === "{") {
      stack.push({ prelude: css.slice(start, i).trim(), at: i + 1 });
      start = i + 1;
    } else if (c === "}") {
      const open = stack.pop();
      if (open?.prelude.includes(needle)) {
        found.push({ selector: open.prelude, layers: stack.map((s) => s.prelude).filter((p) => p.startsWith("@layer")), body: css.slice(open.at, i) });
      }
      start = i + 1;
    } else if (c === ";") {
      start = i + 1;
    }
  }
  return found;
}

describe("the selection in the library's styles", () => {
  const selections = rules("::selection");

  it("is one rule: the ink with the text on ink, in light and dark alike", () => {
    expect(selections.map((r) => r.selector)).toEqual(["::selection"]);
    const declarations = selections[0]!.body
      .split(";")
      .map((d) => d.trim())
      .filter(Boolean);
    expect(declarations).toEqual(["background-color: var(--k-ink)", "color: var(--k-on-ink)"]);
  });

  // The app for Mac gives a find match WebKit's find highlight with an unlayered sheet of its own, which only wins while
  // this rule stays in a layer and without !important.
  it("sits in the base layer, so a page's own unlayered selection colors win over it", () => {
    expect(selections[0]!.layers).toEqual(["@layer base"]);
    expect(selections[0]!.body).not.toContain("!important");
  });
});
