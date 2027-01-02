import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { expect, it } from "vitest";

// Taso draws the dialogs and the command palette. Kaeso's app for Mac puts the window's buttons over the page, and says with
// --k-shell-titlebar how tall their line is.
const css = readFileSync(join(dirname(createRequire(import.meta.url).resolve("@logicplanes/taso/tailwind.css")), "taso.css"), "utf8");
const clear = String.raw`max\(24px, var\(--k-shell-titlebar, 0px\)\)`;

it("keeps a dialog clear of the window's edges, and in the app for Mac of the line of its buttons", () => {
  expect(css).toMatch(new RegExp(String.raw`@utility dialog-limits \{\s*max-height: calc\(100dvh - 2 \* ${clear}\);`));
  expect(css).toMatch(new RegExp(String.raw`@utility dialog-middle \{\s*justify-content: center;\s*padding-block: ${clear};`));
});
