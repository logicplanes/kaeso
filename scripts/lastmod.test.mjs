import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, test } from "node:test";
import { contentHash, gitSeed, lastmodJson, lastmodProblems, liveDate, readLastmod, releasesOf, today, updateLastmod, writeLastmod } from "./lastmod.mjs";

const COMMAND = "pnpm --filter site lastmod";
let dir = "";
afterEach(() => dir && rmSync(dir, { recursive: true, force: true }));

const entry = (hash, date, since = "1.4.0") => ({ hash, date, since });

test("a hash follows the content and nothing else", () => {
  assert.equal(contentHash("Keys and limits"), contentHash(Buffer.from("Keys and limits")));
  assert.notEqual(contentHash("Keys and limits"), contentHash("Keys and limits."));
  assert.match(contentHash(""), /^[\w-]{22}$/);
  assert.equal(today(new Date("2026-12-10T23:30:00Z")), "2026-12-10");
});

test("a page keeps its date while its hash stays, a changed or new page gets a new one, and a removed page leaves", () => {
  const manifest = { "/": entry("a", "2026-10-01"), "/keys": entry("b", "2026-10-02"), "/gone": entry("c", "2026-10-03") };
  const hashes = new Map([
    ["/", "a"],
    ["/keys", "B"],
    ["/new", "d"],
  ]);
  const result = updateLastmod(manifest, hashes, (page) => (page === "/new" ? { date: "2026-12-09", since: "1.5.0" } : { date: "2026-12-10", since: "1.5.0" }));
  assert.deepEqual(result.manifest, { "/": entry("a", "2026-10-01"), "/keys": entry("B", "2026-12-10", "1.5.0"), "/new": entry("d", "2026-12-09", "1.5.0") });
  assert.deepEqual(result.changed, ["/keys", "/new"]);
  assert.deepEqual(result.removed, ["/gone"]);
  assert.deepEqual(updateLastmod(null, new Map([["/", "a"]]), () => ({ date: "2026-12-10", since: "1.5.0" })).manifest, {
    "/": entry("a", "2026-12-10", "1.5.0"),
  });
});

test("names every page whose content no longer matches its date, a merge conflict, and the command that dates them", () => {
  const manifest = { "/": entry("a", "2026-10-01"), "/keys": entry("b", "2026-10-02"), "/gone": entry("c", "2026-10-03") };
  const hashes = new Map([
    ["/", "a"],
    ["/keys", "B"],
    ["/new", "d"],
  ]);
  assert.deepEqual(lastmodProblems({ manifest, conflicted: false }, hashes, "lastmod.json", COMMAND), [
    "/keys changed since 2026-10-02, the date lastmod.json gives it",
    "/new is not in lastmod.json",
    "/gone is in lastmod.json, but no longer a page",
    `run \`${COMMAND}\` to date them`,
  ]);
  const matching = new Map(Object.entries(manifest).map(([page, e]) => [page, e.hash]));
  assert.deepEqual(lastmodProblems({ manifest, conflicted: false }, matching, "lastmod.json", COMMAND), []);
  assert.deepEqual(lastmodProblems({ manifest, conflicted: true }, matching, "lastmod.json", COMMAND), [
    "lastmod.json has a merge conflict",
    `run \`${COMMAND}\` to date them`,
  ]);
});

test("writes one page a line, in address order, as Prettier would, and reads it back", () => {
  dir = mkdtempSync(join(tmpdir(), "kaeso-lastmod-"));
  const file = join(dir, "lastmod.json");
  assert.equal(readLastmod(file, COMMAND), null);
  const manifest = { "/keys": entry("b", "2026-10-02"), "/": entry("a", "2026-10-01") };
  writeLastmod(file, manifest);
  assert.equal(
    readFileSync(file, "utf8"),
    '{\n  "/": { "hash": "a", "date": "2026-10-01", "since": "1.4.0" },\n  "/keys": { "hash": "b", "date": "2026-10-02", "since": "1.4.0" }\n}\n',
  );
  assert.deepEqual(readLastmod(file, COMMAND), { manifest, conflicted: false });
  assert.equal(lastmodJson({}), "{}\n");
  writeFileSync(file, '{ "/": { "hash": "a", "date": "yesterday", "since": "1.4.0" } }');
  assert.throws(() => readLastmod(file, COMMAND), new RegExp(`/ needs a hash, a date \\(YYYY-MM-DD\\) and a version \\(since\\); run \`${COMMAND}\``));
  writeFileSync(file, "{ nope");
  assert.throws(() => readLastmod(file, COMMAND), new RegExp(`is not JSON; restore it from git, or date every page from history with \`${COMMAND} --seed\``));
});

test("reads a manifest with a merge conflict entry by entry, the later date winning", () => {
  dir = mkdtempSync(join(tmpdir(), "kaeso-lastmod-"));
  const file = join(dir, "lastmod.json");
  const line = (page, e) => `  ${JSON.stringify(page)}: ${JSON.stringify(e)}`;
  writeFileSync(
    file,
    [
      "{",
      `${line("/", entry("a", "2026-10-01"))},`,
      "<<<<<<< HEAD",
      `${line("/keys", entry("b", "2026-12-09"))},`,
      `${line("/limits", entry("l", "2026-12-09"))}`,
      "=======",
      `${line("/keys", entry("c", "2026-12-10"))},`,
      `${line("/new", entry("d", "2026-12-10"))}`,
      ">>>>>>> feat/new",
      "}",
      "",
    ].join("\n"),
  );
  assert.deepEqual(readLastmod(file, COMMAND), {
    manifest: { "/": entry("a", "2026-10-01"), "/keys": entry("c", "2026-12-10"), "/limits": entry("l", "2026-12-09"), "/new": entry("d", "2026-12-10") },
    conflicted: true,
  });
});

test("a page goes live with the first release after the version it was dated in", () => {
  const releases = releasesOf("## [Unreleased]\n\n## [1.5.0] - 2026-12-14\n\n- A\n\n## [1.4.10] - 2026-12-01\n\n## [1.4.9] - 2026-11-20\n");
  assert.deepEqual(releases, [
    { version: "1.5.0", date: "2026-12-14" },
    { version: "1.4.10", date: "2026-12-01" },
    { version: "1.4.9", date: "2026-11-20" },
  ]);
  assert.equal(liveDate(entry("a", "2026-12-10", "1.4.10"), releases), "2026-12-14");
  assert.equal(liveDate(entry("a", "2026-11-25", "1.4.9"), releases), "2026-12-01");
  assert.equal(liveDate(entry("a", "2026-12-15", "1.5.0"), releases), "2026-12-15");
  assert.equal(liveDate(entry("a", "2026-12-15", "1.4.10"), releases), "2026-12-15");
  assert.equal(liveDate(entry("a", "2026-12-10", "1.4.10"), []), "2026-12-10");
  assert.equal(liveDate(entry("a", "2026-11-28", "1.4.10-rc.3"), releases), "2026-12-01");
  assert.equal(liveDate(entry("a", "2026-11-18", "1.4.9-rc.12"), releases), "2026-11-20");
});

test("seeds a page from the last commit that touched it and the version the repository had then", () => {
  dir = mkdtempSync(join(tmpdir(), "kaeso-lastmod-"));
  const git = (...args) =>
    execFileSync("git", args, { cwd: dir, env: { ...process.env, GIT_COMMITTER_DATE: "2026-11-21T12:00:00Z", GIT_AUTHOR_DATE: "2026-11-21T12:00:00Z" } });
  git("init", "-q");
  writeFileSync(join(dir, "package.json"), JSON.stringify({ version: "1.4.9" }));
  writeFileSync(join(dir, "keys.md"), "Keys");
  git("add", "package.json", "keys.md");
  git("-c", "user.name=Kaeso", "-c", "user.email=owner@example.com", "commit", "-q", "-m", "Keys");
  writeFileSync(join(dir, "package.json"), JSON.stringify({ version: "1.5.0" }));
  writeFileSync(join(dir, "new.md"), "New");
  assert.deepEqual(gitSeed(["keys.md"], dir), { date: "2026-11-21", since: "1.4.9" });
  assert.equal(gitSeed(["new.md"], dir), null);
  assert.equal(gitSeed([], dir), null);
  assert.equal(gitSeed(["keys.md"], join(dir, "nowhere")), null);
});
