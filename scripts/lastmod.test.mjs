import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, test } from "node:test";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";
import { contentHash, dateLastmod, datesOf, lastmodJson, readLastmod, releaseDay, today, writeLastmod } from "./lastmod.mjs";

let dir = "";
afterEach(() => dir && rmSync(dir, { recursive: true, force: true }));

const entry = (hash, date) => ({ hash, date });

test("a hash follows the content and nothing else", () => {
  assert.equal(contentHash("Keys and limits"), contentHash(Buffer.from("Keys and limits")));
  assert.notEqual(contentHash("Keys and limits"), contentHash("Keys and limits."));
  assert.match(contentHash(""), /^[\w-]{22}$/);
  assert.equal(today(new Date("2026-12-10T23:30:00Z")), "2026-12-10");
});

test("a page keeps its date while its hash stays, a changed or new page gets the day given, and a removed page leaves", () => {
  const manifest = { "/": entry("a", "2026-10-01"), "/keys": entry("b", "2026-10-02"), "/gone": entry("c", "2026-10-03") };
  const hashes = new Map([
    ["/", "a"],
    ["/keys", "B"],
    ["/new", "d"],
  ]);
  const result = dateLastmod(manifest, hashes, "2026-12-10");
  assert.deepEqual(result.manifest, { "/": entry("a", "2026-10-01"), "/keys": entry("B", "2026-12-10"), "/new": entry("d", "2026-12-10") });
  assert.deepEqual(result.changed, ["/keys", "/new"]);
  assert.deepEqual(result.removed, ["/gone"]);
  assert.deepEqual(datesOf(result.manifest), { "/": "2026-10-01", "/keys": "2026-12-10", "/new": "2026-12-10" });
  assert.deepEqual(dateLastmod(null, new Map([["/", "a"]]), "2026-12-10").manifest, { "/": entry("a", "2026-12-10") });
});

test("a page that several pull requests change is dated once, by the release that ships them, and stays so in the next one", () => {
  const live = { "/keys": entry("a", "2026-10-01") };
  const first = dateLastmod(live, new Map([["/keys", "b"]]), "2026-12-03");
  const second = dateLastmod(live, new Map([["/keys", "c"]]), "2026-12-04");
  assert.deepEqual(
    [datesOf(first.manifest), datesOf(second.manifest)],
    [{ "/keys": "2026-12-03" }, { "/keys": "2026-12-04" }],
    "until then, the day of the build",
  );
  const released = dateLastmod(live, new Map([["/keys", "c"]]), "2026-12-14").manifest;
  assert.deepEqual(released, { "/keys": entry("c", "2026-12-14") });
  assert.deepEqual(dateLastmod(released, new Map([["/keys", "c"]]), "2026-12-24").manifest, released);
});

test("writes one page a line, in address order, as Prettier would, and reads it back", () => {
  dir = mkdtempSync(join(tmpdir(), "kaeso-lastmod-"));
  const file = join(dir, "lastmod.json");
  assert.equal(readLastmod(file), null);
  const manifest = { "/keys": entry("b", "2026-10-02"), "/": entry("a", "2026-10-01") };
  writeLastmod(file, manifest);
  assert.equal(readFileSync(file, "utf8"), '{\n  "/": { "hash": "a", "date": "2026-10-01" },\n  "/keys": { "hash": "b", "date": "2026-10-02" }\n}\n');
  assert.deepEqual(readLastmod(file), manifest);
  assert.equal(lastmodJson({}), "{}\n");
  for (const date of ["yesterday", "2026-13-01", "2026-02-30"]) {
    writeFileSync(file, JSON.stringify({ "/": entry("a", date) }));
    assert.throws(() => readLastmod(file), /\/ needs a hash and a date \(YYYY-MM-DD\)/, date);
  }
  writeFileSync(file, JSON.stringify({ "/": { ...entry("a", "2026-10-01"), since: "1.4.0" } }));
  assert.throws(() => readLastmod(file), /and nothing else; only a release writes it/, "a pull request's own entry, kept in a merge");
  writeFileSync(file, "<<<<<<< HEAD\n{}\n");
  assert.throws(() => readLastmod(file), /is not JSON; only a release writes it, so take it from the branch you merge into/);
});

test("the command takes the release's day and nothing else, so nobody dates a page in a pull request by habit", () => {
  assert.equal(releaseDay(["2026-12-14"], "lastmod"), "2026-12-14");
  for (const args of [[], ["--seed"], ["2026-12-14", "x"], ["2026-02-30"]])
    assert.throws(() => releaseDay(args, "lastmod"), /usage: lastmod <the release's date, YYYY-MM-DD>\nOnly the Release workflow runs it/);
});

test("the Release workflow dates the pages of both sites after it set the version, except in a prerelease, and its Tag job takes those files", () => {
  const { jobs } = parse(readFileSync(fileURLToPath(new URL("../.github/workflows/release.yml", import.meta.url)), "utf8"));
  const steps = jobs.prepare.steps;
  const at = (text) => steps.findIndex((step) => step.run?.includes(text));
  const dates = at("kaeso-docs lastmod");
  assert.ok(dates > at("version.mjs set") && dates < at("git diff >"));
  assert.equal(steps[dates].if, "needs.validate.outputs.prerelease != 'true'");
  for (const site of ["docs", "showcase"]) assert.ok(steps[dates].run.includes(`pnpm --filter kaeso-${site} lastmod "$released"`), site);
  const tag = jobs.tag.steps.find((step) => step.run?.includes("git tag --annotate")).run;
  assert.match(tag, /^dates=\(apps\/docs\/lastmod\.json apps\/showcase\/lastmod\.json\)$/m);
  for (const site of ["docs", "showcase"]) assert.ok(readLastmod(fileURLToPath(new URL(`../apps/${site}/lastmod.json`, import.meta.url)))["/"], site);
});
