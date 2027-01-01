import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { test } from "node:test";

const root = new URL("../", import.meta.url);
const { swatches } = createRequire(new URL("packages/tokens/package.json", root))("@logicplanes/taso-tokens/tokens.json");

test("a shared link gives a project the colour the console gives it: as many of them on both sides", () => {
  const known = /const SWATCHES: u32 = (\d+);/.exec(readFileSync(new URL("crates/kaeso-server/src/platform/share/data.rs", root), "utf8"))?.[1];
  assert.equal(Number(known), swatches.length);
});
