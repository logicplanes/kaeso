import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, test } from "node:test";
import { contentHash, gitDate, lastmodJson, lastmodProblems, readLastmod, today, updateLastmod, writeLastmod } from "./lastmod.mjs";

const COMMAND = "pnpm --filter site lastmod";
let dir = "";
afterEach(() => dir && rmSync(dir, { recursive: true, force: true }));

test("a hash follows the content and nothing else", () => {
  assert.equal(contentHash("Keys and limits"), contentHash(Buffer.from("Keys and limits")));
  assert.notEqual(contentHash("Keys and limits"), contentHash("Keys and limits."));
  assert.match(contentHash(""), /^[\w-]{22}$/);
  assert.equal(today(new Date("2026-12-10T23:30:00Z")), "2026-12-10");
});

test("a page keeps its date while its hash stays, a changed or new page gets a new one, and a removed page leaves", () => {
  const manifest = { "/": { hash: "a", date: "2026-10-01" }, "/keys": { hash: "b", date: "2026-10-02" }, "/gone": { hash: "c", date: "2026-10-03" } };
  const hashes = new Map([
    ["/", "a"],
    ["/keys", "B"],
    ["/new", "d"],
  ]);
  const result = updateLastmod(manifest, hashes, (page) => (page === "/new" ? "2026-12-09" : "2026-12-10"));
  assert.deepEqual(result.manifest, {
    "/": { hash: "a", date: "2026-10-01" },
    "/keys": { hash: "B", date: "2026-12-10" },
    "/new": { hash: "d", date: "2026-12-09" },
  });
  assert.deepEqual(result.changed, ["/keys", "/new"]);
  assert.deepEqual(result.removed, ["/gone"]);
  assert.deepEqual(updateLastmod(null, new Map([["/", "a"]]), () => "2026-12-10").manifest, { "/": { hash: "a", date: "2026-12-10" } });
});

test("names every page whose content no longer matches its date, and the command that dates them", () => {
  const manifest = { "/": { hash: "a", date: "2026-10-01" }, "/keys": { hash: "b", date: "2026-10-02" }, "/gone": { hash: "c", date: "2026-10-03" } };
  const hashes = new Map([
    ["/", "a"],
    ["/keys", "B"],
    ["/new", "d"],
  ]);
  assert.deepEqual(lastmodProblems(manifest, hashes, "lastmod.json", COMMAND), [
    "/keys changed since 2026-10-02, the date lastmod.json gives it",
    "/new is not in lastmod.json",
    "/gone is in lastmod.json, but no longer a page",
    `run \`${COMMAND}\` to date them`,
  ]);
  assert.deepEqual(lastmodProblems(manifest, new Map(Object.entries(manifest).map(([p, e]) => [p, e.hash])), "lastmod.json", COMMAND), []);
});

test("writes one page a line, in address order, as Prettier would, and reads it back", () => {
  dir = mkdtempSync(join(tmpdir(), "kaeso-lastmod-"));
  const file = join(dir, "lastmod.json");
  assert.equal(readLastmod(file, COMMAND), null);
  const manifest = { "/keys": { hash: "b", date: "2026-10-02" }, "/": { hash: "a", date: "2026-10-01" } };
  writeLastmod(file, manifest);
  assert.equal(readFileSync(file, "utf8"), '{\n  "/": { "hash": "a", "date": "2026-10-01" },\n  "/keys": { "hash": "b", "date": "2026-10-02" }\n}\n');
  assert.deepEqual(readLastmod(file, COMMAND), manifest);
  assert.equal(lastmodJson({}), "{}\n");
  writeFileSync(file, '{ "/": { "hash": "a", "date": "yesterday" } }');
  assert.throws(() => readLastmod(file, COMMAND), new RegExp(`/ needs a hash and a date \\(YYYY-MM-DD\\); run \`${COMMAND}\``));
});

test("dates a file from the last commit that touched it, and nothing from a file no commit did", () => {
  dir = mkdtempSync(join(tmpdir(), "kaeso-lastmod-"));
  const git = (...args) =>
    execFileSync("git", args, { cwd: dir, env: { ...process.env, GIT_COMMITTER_DATE: "2026-11-21T12:00:00Z", GIT_AUTHOR_DATE: "2026-11-21T12:00:00Z" } });
  git("init", "-q");
  writeFileSync(join(dir, "keys.md"), "Keys");
  git("add", "keys.md");
  git("-c", "user.name=Kaeso", "-c", "user.email=owner@example.com", "commit", "-q", "-m", "Keys");
  writeFileSync(join(dir, "new.md"), "New");
  assert.equal(gitDate(["keys.md"], dir), "2026-11-21");
  assert.equal(gitDate(["new.md"], dir), null);
  assert.equal(gitDate([], dir), null);
  assert.equal(gitDate(["keys.md"], join(dir, "nowhere")), null);
});
