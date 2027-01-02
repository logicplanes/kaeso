import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const at = (path) => new URL(`../${path}`, import.meta.url);
const table = JSON.parse(readFileSync(at("crates/kaeso-server/assets/inter-medium.json"), "utf8"));

test("the letters of a shared link's picture are made from the fonts the library has now", () => {
  assert.ok(Object.keys(table.made_from).length > 0);
  for (const [file, made] of Object.entries(table.made_from)) {
    const now = createHash("sha256")
      .update(readFileSync(at(`packages/ui/node_modules/@logicplanes/taso/dist/fonts/${file}`)))
      .digest("hex");
    assert.equal(made, now, `${file} changed: run scripts/picture-font.py`);
  }
});

test("every letter has a place in the table of the room between two", () => {
  for (const [letter, [left, right, advance]] of Object.entries(table.letters)) {
    assert.equal([...letter].length, 1);
    assert.ok(Number.isInteger(table.between[left]?.[right]), letter);
    assert.ok(advance >= 0, letter);
  }
});
