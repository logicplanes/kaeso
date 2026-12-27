import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { test } from "node:test";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { iconEntries, readIcons, vocabulary } from "./icon-list.mjs";

const code = `export const icons = {
  key: Key,
  delete: Trash,
  /** @deprecated The same as \`key\`; the next minor release removes it. */
  pass: Key,
} as const satisfies Record<string, IconData>;`;

test("a name on its way out is no icon to choose", () => {
  assert.deepEqual(vocabulary(code), ["key", "delete"]);
});

test("an icon stands with its meaning, where Kaeso shows it and what others call it", () => {
  const { icons, missing } = iconEntries(
    ["key", "delete"],
    { Kaeso: { key: "API key" }, Actions: { delete: "Delete" } },
    { delete: { where: "Menus", also: ["trash"] } },
  );
  assert.deepEqual(icons, [
    { group: "Kaeso", name: "key", says: "API key", where: "", also: [] },
    { group: "Actions", name: "delete", says: "Delete", where: "Menus", also: ["trash"] },
  ]);
  assert.deepEqual(missing, []);
});

test("a new icon nobody has explained is named, so that the build can stop", () => {
  assert.deepEqual(iconEntries(["key", "flask"], { Kaeso: { key: "API key" } }, {}).missing, ["flask"]);
});

test("the library's own icons are all explained, each once", () => {
  const showcase = join(dirname(fileURLToPath(import.meta.url)), "..");
  const { icons, missing, from } = readIcons(showcase);
  assert.ok(existsSync(join(showcase, "../..", from)), `${from} is where the meanings are`);
  assert.deepEqual(missing, []);
  assert.equal(new Set(icons.map((i) => i.name)).size, icons.length);
  assert.ok(icons.length > 100);
});
