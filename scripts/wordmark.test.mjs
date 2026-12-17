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

test("the share image and the embedded stats view include every letter of the wordmark", () => {
  for (const file of ["crates/kaeso-server/src/platform/share/image.rs", "crates/kaeso-server/assets/mcp-stats.html"]) {
    const source = read(file);
    for (const d of wordmark.paths) assert.ok(source.includes(d), file);
  }
});
