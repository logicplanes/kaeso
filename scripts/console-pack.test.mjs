import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { brotliDecompressSync, gunzipSync } from "node:zlib";
import { pack, wrongTwins } from "../deploy/console/pack.mjs";

const SCRIPT = fileURLToPath(new URL("../deploy/console/pack.mjs", import.meta.url));
const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const CODE = "export const plans = ['free', 'team', 'enterprise'];\n".repeat(40);

function build(t) {
  const folder = mkdtempSync(join(tmpdir(), "kaeso-pack-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  mkdirSync(join(folder, "marks"));
  writeFileSync(join(folder, "index-a1b2c3d.js"), CODE);
  writeFileSync(join(folder, "marks/openai-a1b2c3d.svg"), `<svg xmlns="http://www.w3.org/2000/svg">${"<path d='M0 0h24v24H0z'/>".repeat(20)}</svg>`);
  writeFileSync(join(folder, "tiny-a1b2c3d.js"), "1;");
  writeFileSync(join(folder, "inter-a1b2c3d.woff2"), Buffer.alloc(4096));
  return folder;
}

const run = (...args) => spawnSync(process.execPath, [SCRIPT, ...args], { encoding: "utf8" });

test("every text file gets a Brotli and a gzip twin that unpack to it, and a font, an image or a file that wouldn't shrink gets none", async (t) => {
  const folder = build(t);
  await pack(folder);
  for (const file of ["index-a1b2c3d.js", "marks/openai-a1b2c3d.svg"]) {
    const raw = readFileSync(join(folder, file));
    assert.deepEqual(brotliDecompressSync(readFileSync(join(folder, `${file}.br`))), raw);
    assert.deepEqual(gunzipSync(readFileSync(join(folder, `${file}.gz`))), raw);
  }
  for (const file of ["tiny-a1b2c3d.js", "inter-a1b2c3d.woff2"]) for (const ending of [".br", ".gz"]) assert.ok(!existsSync(join(folder, file + ending)), file);
  assert.deepEqual(wrongTwins(folder), []);
});

test("a twin of an older file, one without its file and a broken one are named, and the image's build ends there", async (t) => {
  const folder = build(t);
  await pack(folder);
  assert.equal(run("--check", folder).status, 0);
  writeFileSync(join(folder, "index-a1b2c3d.js"), `${CODE}// changed after it was packed`);
  rmSync(join(folder, "marks/openai-a1b2c3d.svg"));
  writeFileSync(join(folder, "tiny-a1b2c3d.js.br"), "not packed at all");
  const wrong = ["index-a1b2c3d.js.br", "index-a1b2c3d.js.gz", "marks/openai-a1b2c3d.svg.br", "marks/openai-a1b2c3d.svg.gz", "tiny-a1b2c3d.js.br"];
  assert.deepEqual(
    wrongTwins(folder)
      .map((file) => file.slice(folder.length + 1))
      .sort(),
    wrong,
  );
  const { status, stderr } = run("--check", folder);
  assert.equal(status, 1);
  for (const file of wrong) assert.ok(stderr.includes(file), file);
});

test("the image packs the files it serves, after the last change to them, and Caddy hands the twins out only for them", () => {
  const steps = read("deploy/console.Dockerfile");
  assert.match(
    steps,
    /pnpm --filter kaeso-console\.\.\. build[\s\S]*-name '\*\.map' -delete \\\n {2}&& node deploy\/console\/pack\.mjs apps\/console\/dist\/assets \\\n/,
  );
  const caddyfile = read("deploy/console/Caddyfile");
  const assets = /\n\thandle \/assets\/\* \{\n([\s\S]*?)\n\t\}\n/.exec(caddyfile)?.[1] ?? "";
  assert.match(assets, /file_server \{\n\t\t\tprecompressed br gzip\n\t\t\}/);
  // The page itself is a template: a packed one would be sent with its placeholders.
  assert.equal(caddyfile.split("precompressed").length - 1, 1 + (caddyfile.match(/#.*precompressed/g)?.length ?? 0));
});
