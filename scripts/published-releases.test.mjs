import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";
import { BY_HAND, previousManifest, sincePublished, versionsBefore } from "./published-releases.mjs";

const root = fileURLToPath(new URL("..", import.meta.url));
const workflow = parse(readFileSync(join(root, ".github/workflows/release.yml"), "utf8"));
const step = (job, text) => workflow.jobs[job].steps.find((each) => each.run?.includes(text)).run;

test("the last release is the newest tag GitHub has a release for, and one marked as a pre-release only when its version is one", () => {
  const published = (...releases) => new Map(releases.map(([tag, prerelease = false]) => [tag, { prerelease, assets: [] }]));
  assert.deepEqual(sincePublished(["v1.1.0", "v1.0.0"], published(["v1.1.0"], ["v1.0.0"])), { since: "v1.1.0", withdrawn: [] });
  assert.deepEqual(sincePublished(["v1.1.0-rc.1", "v1.0.0"], published(["v1.1.0-rc.1", true], ["v1.0.0"])), { since: "v1.1.0-rc.1", withdrawn: [] });
  assert.deepEqual(sincePublished(["v1.1.1", "v1.1.0", "v1.0.0"], published(["v1.1.0", true], ["v1.0.0"])), { since: "v1.0.0", withdrawn: ["1.1.1", "1.1.0"] });
  assert.deepEqual(sincePublished([], published()), { since: null, withdrawn: [] });
  assert.throws(() => sincePublished(["v1.0.0"], published()), /no release for any of 1 tags/);
});

const compose = (version, proxy) =>
  `services:\n${["gateway", "console", "updater"].map((name) => `  ${name}:\n    image: ghcr.io/logicplanes/kaeso-${name}:${version}\n`).join("")}  docker-proxy:\n    command: [${proxy}]\n`;

/** A repository with the workflow's scripts, and a `gh` that knows only the releases it is given. */
function repository(t) {
  const dir = mkdtempSync(join(tmpdir(), "withdrawn-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const repo = join(dir, "repo");
  const temp = join(dir, "temp");
  for (const path of ["scripts", "deploy", "crates/kaeso-store/migrations/postgres", "crates/kaeso-store/migrations/clickhouse"])
    mkdirSync(join(repo, path), { recursive: true });
  for (const name of readdirSync(join(root, "scripts"))) if (/(?<!\.test)\.mjs$/.test(name)) cpSync(join(root, "scripts", name), join(repo, "scripts", name));
  symlinkSync(join(root, "node_modules"), join(repo, "node_modules"));
  writeFileSync(join(repo, ".gitignore"), "node_modules\n");
  for (const name of ["postgres/1_a.sql", "clickhouse/1_a.sql"]) writeFileSync(join(repo, "crates/kaeso-store/migrations", name), "");
  mkdirSync(join(temp, "published"), { recursive: true });
  for (const image of ["gateway", "console", "updater"]) writeFileSync(join(temp, "published", image), `sha256:${"a".repeat(64)}\n`);
  mkdirSync(join(dir, "releases"));
  mkdirSync(join(dir, "bin"));
  writeFileSync(
    join(dir, "bin", "gh"),
    `#!/usr/bin/env node
const fs = require("node:fs");
const args = process.argv.slice(2);
const dir = ${JSON.stringify(join(dir, "releases"))};
if (args[0] === "api") for (const tag of fs.readdirSync(dir)) console.log(JSON.stringify({ tag, prerelease: false, assets: ["compose.yaml", "release.json"] }));
else if (args[1] === "download") fs.copyFileSync(dir + "/" + args[2], args[args.indexOf("--output") + 1]);
else process.exit(1);
`,
  );
  chmodSync(join(dir, "bin", "gh"), 0o755);
  const env = {
    ...process.env,
    PATH: `${join(dir, "bin")}:${process.env.PATH}`,
    RUNNER_TEMP: temp,
    GITHUB_STEP_SUMMARY: join(dir, "summary"),
    GITHUB_REPOSITORY: "logicplanes/kaeso",
  };
  const git = (...args) => execFileSync("git", args, { cwd: repo, encoding: "utf8" }).trim();
  git("init", "--quiet", "--initial-branch=prod");
  for (const [key, value] of [
    ["user.email", "release@example.com"],
    ["user.name", "Release"],
    ["commit.gpgsign", "false"],
    ["tag.gpgsign", "false"],
  ])
    git("config", key, value);
  const tagging = step("tag", "git tag --annotate");
  const from = tagging.indexOf('message=(--message "Kaeso $VERSION")');
  const annotate = tagging.slice(from, tagging.indexOf("\n", tagging.indexOf("git tag --annotate")));
  return {
    /** Tags a version as the Tag job does, writes its release.json as its job does, and publishes it unless it is withdrawn. */
    release(version, { proxy = "a", manual = false, withdrawn = false, beside = "" } = {}) {
      writeFileSync(join(repo, "deploy/compose.yaml"), compose(version, proxy));
      git("add", ".");
      git("commit", "--quiet", "--message", `Change something for ${version}`);
      const run = (script) =>
        spawnSync("bash", ["-c", script], {
          cwd: repo,
          encoding: "utf8",
          env: { ...env, VERSION: version, MANUAL: String(manual), RUNS_BESIDE: beside, GITHUB_SHA: git("rev-parse", "HEAD") },
        });
      assert.equal(run(annotate).status, 0);
      const written = run(step("release-manifest", "scripts/release-manifest.mjs"));
      if (written.status !== 0) return { error: written.stderr };
      const manifest = JSON.parse(readFileSync(join(temp, "manifest/release.json"), "utf8"));
      if (!withdrawn) writeFileSync(join(dir, "releases", `v${version}`), JSON.stringify(manifest));
      return { manual: manifest.manual, since: manifest.manual_since, ...(manifest.runs_beside && { beside: manifest.runs_beside }) };
    },
    summary: () => readFileSync(join(dir, "summary"), "utf8"),
    git,
  };
}

test("release.json names the oldest release seen to run beside it, or says nothing", (t) => {
  const { release } = repository(t);
  assert.deepEqual(release("1.0.0"), { manual: false, since: null });
  assert.deepEqual(release("1.1.0", { beside: "1.0.0" }), { manual: false, since: null, beside: "1.0.0" });
  assert.match(release("1.2.0", { beside: "the last" }).error, /the last is not a version/);
});

test("the releases tried beside a new one are the newest that people could install", () => {
  const git = () => "v1.3.0\nv1.2.0\nv1.1.0\nv1.0.1\nv1.0.0\n";
  const gh = () => ["v1.3.0", "v1.1.0", "v1.0.1", "v1.0.0"].map((tag) => JSON.stringify({ tag, prerelease: false, assets: ["release.json"] })).join("\n");
  assert.deepEqual(versionsBefore({ version: "1.3.0", repository: "a/b", count: 2, git, gh }), ["1.1.0", "1.0.1"]);
  assert.deepEqual(versionsBefore({ version: "1.4.0", repository: "a/b", count: 9, git, gh }), ["1.3.0", "1.1.0", "1.0.1", "1.0.0"]);
});

test("a release after a withdrawn one without steps by hand needs none, and names the last that did", (t) => {
  const { release } = repository(t);
  assert.deepEqual(release("1.0.0", { manual: true }), { manual: true, since: "1.0.0" });
  assert.deepEqual(release("1.1.0", { withdrawn: true }), { manual: false, since: "1.0.0" });
  assert.deepEqual(release("1.1.1"), { manual: false, since: "1.0.0" });
});

test("a step by hand that came with a withdrawn release still counts, whether its compose file or the maintainer asked for it", (t) => {
  for (const change of [{ proxy: "b" }, { proxy: "a", manual: true }]) {
    const { release, summary } = repository(t);
    assert.deepEqual(release("1.0.0"), { manual: false, since: null });
    assert.deepEqual(release("1.1.0", { ...change, withdrawn: true }), { manual: true, since: "1.1.0" });
    assert.deepEqual(release("1.1.1", { proxy: change.proxy, withdrawn: true }), { manual: true, since: "1.1.1" }, "withdrawn twice in a row");
    assert.deepEqual(release("1.1.2", { proxy: change.proxy }), { manual: true, since: "1.1.2" });
    if (change.manual) assert.match(summary(), /Installs update to 1\.1\.2 by hand: it or the withdrawn v1\.1\.0 was marked so/);
    assert.deepEqual(release("1.1.3", { proxy: change.proxy }), { manual: false, since: "1.1.2" }, "and only once");
  }
});

test("a step by hand that is taken back before anyone got it doesn't count", (t) => {
  const { release } = repository(t);
  release("1.0.0");
  assert.deepEqual(release("1.1.0", { proxy: "b", withdrawn: true }), { manual: true, since: "1.1.0" });
  assert.deepEqual(release("1.1.1"), { manual: false, since: null });
});

test("without any release.json to follow, or without an answer from GitHub, the release stops", (t) => {
  const { release, git } = repository(t);
  assert.deepEqual(release("1.0.0", { withdrawn: true }), { manual: false, since: null }, "the very first one follows none");
  assert.match(release("1.0.1").error, /no release before 1\.0\.1 has a release\.json/);
  const failing = () => {
    throw new Error("gh: Bad credentials (HTTP 401)");
  };
  assert.throws(() => previousManifest({ version: "1.0.1", repository: "logicplanes/kaeso", git: (args) => git(...args), gh: failing }), /HTTP 401/);
});

test("the Tag job writes the line that says a release needs steps by hand as the next release reads it", () => {
  assert.ok(step("tag", "git tag --annotate").includes(`--message "${BY_HAND}"`));
  assert.equal(workflow.jobs.tag.env.MANUAL, "${{ inputs.manual }}");
});
