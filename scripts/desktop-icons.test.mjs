import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { catalog, catalogFiles } from "./desktop-icons.mjs";

const app = fileURLToPath(new URL("../apps/desktop/Kaeso", import.meta.url));
const files = (dir) =>
  readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name !== ".DS_Store")
    .map((entry) => join(entry.parentPath, entry.name));
const swift = files(app)
  .filter((path) => path.endsWith(".swift"))
  .map((path) => [path.slice(app.length + 1), readFileSync(path, "utf8")]);

test("the app for Mac's icons are the UI library's drawings", async () => {
  const committed = Object.fromEntries(files(catalog).map((path) => [path.slice(catalog.length + 1), readFileSync(path, "utf8")]));
  assert.deepEqual(committed, await catalogFiles(), "run `pnpm build:packages && node scripts/desktop-icons.mjs`");
});

test("the app for Mac draws no symbol of the system's", () => {
  const symbols = swift.flatMap(([path, text]) => [...text.matchAll(/\b(?:systemName|systemSymbolName|systemImage)\b/g)].map(([name]) => `${path}: ${name}`));
  assert.deepEqual(symbols, []);
});

test("the app for Mac uses every icon in its catalog", async () => {
  const code = swift.map(([, text]) => text).join("\n");
  const images = Object.keys(await catalogFiles()).filter((path) => path.endsWith(".svg"));
  const name = (path) => path.replace(/^.*[\\/]|\.svg$/g, "").replace(/-(\w)/g, (_, letter) => letter.toUpperCase());
  assert.deepEqual(
    images.map(name).filter((image) => !new RegExp(`\\.${image}\\b`).test(code)),
    [],
  );
});
