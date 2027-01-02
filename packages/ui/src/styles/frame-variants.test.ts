import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { BESIDE } from "@logicplanes/taso/parts";
import { matchesOn, type Screen } from "../../test/screen.js";

const css = readFileSync(join(process.cwd(), "src/styles/kaeso.css"), "utf8");
const query = (name: string) => new RegExp(`@custom-variant ${name} \\{[\\s\\S]*?@media (.+) \\{`).exec(css)![1]!;
/** The stylesheet writes widths in ranges, which leave no gap between two; the code writes the same with min and max. */
const plain = (media: string) =>
  media
    .replaceAll("48rem", "768px")
    .replace(/\((width|height) >= (\d+)px\)/g, "(min-$1: $2px)")
    .replace(/\((width|height) < (\d+)px\)/g, (_, side: string, px: string) => `(max-${side}: ${Number(px) - 1}px)`);

it.each([
  ["a small window of 767px", { width: 767 }, false],
  ["a window of 768px, however low", { width: 768, height: 300 }, true],
  ["a tablet held upright", { width: 820, height: 1180, touch: true }, true],
  ["a phone held sideways", { width: 844, height: 390, touch: true }, false],
] satisfies [string, Screen, boolean][])("an app frame has its sidebar or its bar on %s: %s", (_name, size, expected) => {
  expect(plain(query("beside"))).toBe(BESIDE);
  expect(matchesOn(size, plain(query("bar")))).toBe(!expected);
});
