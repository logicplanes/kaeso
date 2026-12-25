import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { lockup, wordmark } from "../packages/ui/src/components/logo/paths.ts";

const read = (file) => readFileSync(new URL("../" + file, import.meta.url), "utf8");
const paths = (svg) => [...svg.matchAll(/<path d="([^"]+)"/g)].map((match) => match[1]);

test("both README themes draw the complete lockup with the same five letters as the interface", () => {
  for (const theme of ["light", "dark"]) {
    const svg = read(`.github/assets/kaeso-logo-${theme}.svg`);
    assert.ok(svg.includes(`viewBox="${lockup.viewBox}"`));
    assert.ok(svg.includes(`transform="${lockup.wordmarkTransform}"`));
    assert.deepEqual(paths(svg), [...lockup.paths, ...wordmark.paths]);
  }
});

test("the startup page and the email artwork frame the same letters as the navigation", () => {
  const page = read("deploy/compose.yaml");
  const [logo] = page.match(/<svg class="brand".*?<\/svg>/s);
  for (const svg of [logo, read("crates/kaeso-mail/assets/wordmark-light.svg")]) {
    assert.ok(svg.includes(`viewBox="${wordmark.viewBox}"`));
    assert.deepEqual(paths(svg), wordmark.paths);
  }
});

// apps/mcp-views/scripts/view.mjs looks for them in the stats view it builds.
test("the share image includes every letter of the wordmark", () => {
  const source = read("crates/kaeso-server/src/platform/share/image.rs");
  for (const d of wordmark.paths) assert.ok(source.includes(d), d);
});
