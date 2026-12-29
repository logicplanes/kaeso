import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

test("a shared link gives a project the colour the console gives it: as many of them on both sides", () => {
  const list = /export const swatches = \[([\s\S]*?)\n\] as const;/.exec(read("packages/tokens/src/tokens.ts"))?.[1] ?? "";
  const known = /const SWATCHES: u32 = (\d+);/.exec(read("crates/kaeso-server/src/platform/share/data.rs"))?.[1];
  assert.equal(Number(known), list.match(/\{ name: /g)?.length);
});
