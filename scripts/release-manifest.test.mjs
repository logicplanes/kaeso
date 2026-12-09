import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { latestMigrations, manifest, manualSince, pin, previousManifest, proxyChanged, sha256, sourceCommit } from "./release-manifest.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const digest = (c) => `sha256:${c.repeat(64)}`;
const digests = { gateway: digest("a"), console: digest("b"), updater: digest("c") };
const commit = "5388ad0b98aa3d957fea99e200259842bf746680";
const migrations = { postgres: "20261017140001_updates", clickhouse: "0002_usage_rollups" };
const compose = (v, extra = "") =>
  `services:\n  gateway:\n    image: ghcr.io/logicplanes/kaeso-gateway:${v}\n  console:\n    image: ghcr.io/logicplanes/kaeso-console:${v}\n  updater:\n    image: ghcr.io/logicplanes/kaeso-updater:${v}\n  caddy:\n    image: caddy:2${extra}\n`;
const pinned = (v) =>
  `services:\n  gateway:\n    image: ghcr.io/logicplanes/kaeso-gateway:${v}@${digest("a")}\n  console:\n    image: ghcr.io/logicplanes/kaeso-console:${v}@${digest("b")}\n  updater:\n    image: ghcr.io/logicplanes/kaeso-updater:${v}@${digest("c")}\n  caddy:\n    image: caddy:2\n`;

test("the published compose file pins every Kaeso image to its version and digest", () => {
  assert.equal(pin(compose("3.4.6"), "3.4.6", digests), pinned("3.4.6"));
  assert.throws(() => pin(compose("3.4.5"), "3.4.6", digests), /no ghcr\.io\/logicplanes\/kaeso-gateway:3\.4\.6 to pin/);
  assert.throws(() => pin(compose("3.4.6").replace(/  updater:\n.*\n/, ""), "3.4.6", digests), /kaeso-updater:3\.4\.6/);
});

test("the manifest names every image by digest, the published compose file by hash and the latest migrations", () => {
  const file = Buffer.from(compose("3.4.6"));
  const m = manifest({ version: "3.4.6", commit, digests, compose: file, migrations, previousCompose: compose("3.4.5") });
  assert.deepEqual(m, {
    schema: 1,
    version: "3.4.6",
    commit,
    manual: false,
    manual_since: null,
    updater_protocol: 2,
    images: {
      gateway: { name: "ghcr.io/logicplanes/kaeso-gateway", digest: digest("a") },
      console: { name: "ghcr.io/logicplanes/kaeso-console", digest: digest("b") },
      updater: { name: "ghcr.io/logicplanes/kaeso-updater", digest: digest("c") },
    },
    compose: { name: "compose.yaml", sha256: sha256(pinned("3.4.6")) },
    migrations,
  });
});

test("a compose file that changes beyond the image versions installs through the updater's protocol 2", () => {
  const changed = manifest({
    version: "3.4.6",
    commit,
    digests,
    migrations,
    compose: Buffer.from(compose("3.4.6", "\n  extra: {}")),
    previousCompose: compose("3.4.5"),
  });
  assert.equal(changed.manual, false);
  assert.equal(changed.manual_since, null);
  assert.equal(changed.updater_protocol, 2);
  const marked = manifest({ version: "3.4.6", commit, digests, migrations, compose: Buffer.from(compose("3.4.6")), manual: true });
  assert.equal(marked.manual, true);
});

test("a change to docker-proxy or its network needs steps by hand", () => {
  const withProxy = (command, network = "    internal: true\n", logging = "json-file") =>
    `x-logging: &logging\n  driver: ${logging}\nservices:\n  gateway:\n    image: ghcr.io/logicplanes/kaeso-gateway:3.4.6\n  docker-proxy:\n    image: wollomatic/socket-proxy:1.13.2\n    logging: *logging\n    command: [${command}]\nnetworks:\n  docker:\n${network}`;
  const before = withProxy("-allowfrom=updater");
  assert.equal(proxyChanged(before, withProxy("-allowfrom=updater")), false);
  assert.equal(proxyChanged(before, before.replace("3.4.6", "3.4.7").replace("gateway:\n", "gateway:\n    read_only: true\n")), false);
  assert.equal(proxyChanged(before, withProxy("-allowfrom=updater,updater-runner")), true);
  assert.equal(proxyChanged(before, withProxy("-allowfrom=updater", "    internal: false\n")), true);
  assert.equal(proxyChanged(before, withProxy("-allowfrom=updater", "    internal: true\n", "local")), true, "an anchor it uses counts");
  assert.equal(proxyChanged(null, before), false);
  const proxied = manifest({
    version: "3.4.6",
    commit,
    digests,
    migrations,
    compose: Buffer.from(compose("3.4.6", "\n  docker-proxy: {}")),
    previousCompose: compose("3.4.5"),
  });
  assert.equal(proxied.manual, true);
  assert.equal(proxied.manual_since, "3.4.6");
  assert.equal(proxied.updater_protocol, 2);
});

test("the last release with steps by hand carries on to every later release", () => {
  assert.equal(manualSince({ version: "3.4.7", manual: false, previous: { manual_since: "3.4.6" } }), "3.4.6");
  assert.equal(manualSince({ version: "3.4.7", manual: true, previous: { manual_since: "3.4.6" } }), "3.4.7");
  assert.equal(manualSince({ version: "3.4.7", manual: false, previous: null }), null);
  const m = manifest({ version: "3.4.7", commit, digests, migrations, compose: Buffer.from(compose("3.4.7")), previous: { manual_since: "3.4.6" } });
  assert.equal(m.manual, false);
  assert.equal(m.manual_since, "3.4.6");
});

test("missing digests, commits, migrations and versions are refused", () => {
  const file = Buffer.from(compose("3.4.6"));
  assert.throws(() => manifest({ version: "3.4", commit, digests, migrations, compose: file }), /not a version/);
  assert.throws(() => manifest({ version: "3.4.6", commit: "main", digests, migrations, compose: file }), /not a commit/);
  assert.throws(
    () => manifest({ version: "3.4.6", commit, digests: { ...digests, updater: "latest" }, migrations, compose: file }),
    /updater image has no digest/,
  );
  assert.throws(() => manifest({ version: "3.4.6", commit, digests, compose: file }), /latest migrations/);
});

function repository() {
  const dir = mkdtempSync(join(tmpdir(), "release-commit-"));
  const run = (...args) => execFileSync("git", args, { cwd: dir, encoding: "utf8" }).trim();
  run("init", "--quiet", "--initial-branch=prod");
  run("config", "user.email", "release@example.com");
  run("config", "user.name", "Release");
  run("config", "commit.gpgsign", "false");
  run("config", "tag.gpgsign", "false");
  run("commit", "--quiet", "--allow-empty", "--message", "Add a feature");
  return { dir, run, head: () => run("rev-parse", "HEAD") };
}

test("with a release commit on top, release.json names the commit the workflow ran on, as its attestations do", () => {
  const repo = repository();
  try {
    const prod = repo.head();
    repo.run("commit", "--quiet", "--allow-empty", "--message", "Release 3.4.6");
    repo.run("tag", "--annotate", "v3.4.6", "--message", "Kaeso 3.4.6");
    const tagged = repo.head();
    assert.notEqual(tagged, prod);
    assert.equal(sourceCommit({ cwd: repo.dir, version: "3.4.6", commit: prod }), prod);
    assert.throws(() => sourceCommit({ cwd: repo.dir, version: "3.4.6", commit: tagged }), /not the commit the Release workflow ran on/);
  } finally {
    rmSync(repo.dir, { recursive: true, force: true });
  }
});

test("without a release commit, the tagged commit is the one the workflow ran on", () => {
  const repo = repository();
  try {
    const prod = repo.head();
    repo.run("tag", "--annotate", "v3.4.6", "--message", "Kaeso 3.4.6");
    assert.equal(sourceCommit({ cwd: repo.dir, version: "3.4.6", commit: prod }), prod);
    assert.throws(() => sourceCommit({ cwd: repo.dir, version: "3.4.6", commit }), /not the commit/);
  } finally {
    rmSync(repo.dir, { recursive: true, force: true });
  }
});

test("a previous release that shipped release.json must hand it on", () => {
  const repo = repository();
  try {
    repo.run("tag", "--annotate", "v3.4.4", "--message", "Kaeso 3.4.4");
    mkdirSync(join(repo.dir, "scripts"));
    writeFileSync(join(repo.dir, "scripts", "release-manifest.mjs"), "");
    repo.run("add", ".");
    repo.run("commit", "--quiet", "--message", "Write release.json");
    repo.run("tag", "--annotate", "v3.4.5", "--message", "Kaeso 3.4.5");
    writeFileSync(join(repo.dir, "previous.json"), JSON.stringify({ manual_since: "3.4.5" }));
    assert.equal(previousManifest({ cwd: repo.dir, tag: undefined }), null);
    assert.equal(previousManifest({ cwd: repo.dir, tag: "v3.4.4" }), null, "releases before release.json existed have none");
    assert.throws(() => previousManifest({ cwd: repo.dir, tag: "v3.4.5" }), /v3\.4\.5 shipped release\.json, but it wasn't given/);
    assert.deepEqual(previousManifest({ cwd: repo.dir, tag: "v3.4.5", path: join(repo.dir, "previous.json") }), { manual_since: "3.4.5" });
  } finally {
    rmSync(repo.dir, { recursive: true, force: true });
  }
});

test("the latest migrations are the last files of each database", () => {
  const dir = mkdtempSync(join(tmpdir(), "release-migrations-"));
  try {
    mkdirSync(join(dir, "postgres"));
    mkdirSync(join(dir, "clickhouse"));
    for (const name of ["20261001000000_a.sql", "20261017140001_updates.sql", "20261002000000_b.sql"]) writeFileSync(join(dir, "postgres", name), "");
    for (const name of ["0001_request_log.sql", "0002_usage_rollups.sql"]) writeFileSync(join(dir, "clickhouse", name), "");
    assert.deepEqual(latestMigrations(dir), migrations);
    rmSync(join(dir, "clickhouse", "0001_request_log.sql"));
    rmSync(join(dir, "clickhouse", "0002_usage_rollups.sql"));
    assert.throws(() => latestMigrations(dir), /clickhouse has no migrations/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  assert.deepEqual(Object.keys(latestMigrations(join(here, "../crates/kaeso-store/migrations"))), ["postgres", "clickhouse"]);
});

test("the command line writes the manifest from the digest files, the migrations and the previous release", () => {
  const repo = repository();
  try {
    const prod = repo.head();
    repo.run("commit", "--quiet", "--allow-empty", "--message", "Release 3.4.6");
    repo.run("tag", "--annotate", "v3.4.6", "--message", "Kaeso 3.4.6");
    const dir = repo.dir;
    for (const [service, value] of Object.entries(digests)) writeFileSync(join(dir, service), `${value}\n`);
    writeFileSync(join(dir, "compose.yaml"), compose("3.4.6"));
    writeFileSync(join(dir, "previous.yaml"), compose("3.4.5"));
    writeFileSync(join(dir, "previous.json"), JSON.stringify({ manual_since: "3.4.4" }));
    mkdirSync(join(dir, "migrations", "postgres"), { recursive: true });
    mkdirSync(join(dir, "migrations", "clickhouse"));
    writeFileSync(join(dir, "migrations", "postgres", "20261017140001_updates.sql"), "");
    writeFileSync(join(dir, "migrations", "clickhouse", "0002_usage_rollups.sql"), "");
    const args = (sha) => [
      join(here, "release-manifest.mjs"),
      "--version",
      "3.4.6",
      "--commit",
      sha,
      "--digests",
      dir,
      "--compose",
      join(dir, "compose.yaml"),
      "--migrations",
      join(dir, "migrations"),
      "--previous",
      join(dir, "previous.yaml"),
      "--previous-tag",
      "v3.4.6",
      "--previous-manifest",
      join(dir, "previous.json"),
      "--manual",
      "false",
      "--compose-out",
      join(dir, "published.yaml"),
    ];
    const m = JSON.parse(execFileSync(process.execPath, args(prod), { cwd: dir, encoding: "utf8" }));
    assert.equal(m.commit, prod);
    const published = readFileSync(join(dir, "published.yaml"), "utf8");
    assert.equal(published, pinned("3.4.6"));
    assert.equal(m.compose.sha256, sha256(published));
    assert.equal(m.images.console.digest, digest("b"));
    assert.equal(m.manual, false);
    assert.equal(m.manual_since, "3.4.4");
    assert.deepEqual(m.migrations, migrations);
    assert.throws(
      () => execFileSync(process.execPath, args(repo.head()), { cwd: dir, encoding: "utf8", stdio: "pipe" }),
      /not the commit the Release workflow ran on/,
    );
  } finally {
    rmSync(repo.dir, { recursive: true, force: true });
  }
});

test("the app for Mac goes on the GitHub release before it is published, since a published release takes no more files", () => {
  const workflow = readFileSync(join(here, "..", ".github", "workflows", "release.yml"), "utf8");
  const release = workflow.slice(workflow.indexOf("\n  github-release:"), workflow.indexOf("\n  app-for-mac:"));
  assert.match(release, /\n {4}needs:\n(?: {6}- [\w-]+\n)* {6}- app-for-mac\n {6}- attest-app-for-mac\n/);
  assert.match(release, /name: app-for-mac\n/);
  const attest = workflow.slice(workflow.indexOf("\n  attest-app-for-mac:"));
  assert.match(attest, /subject-path: \$\{\{ runner\.temp \}\}\/app\/Kaeso-\$\{\{ needs\.validate\.outputs\.version \}\}\.dmg/);
  const collect = release.indexOf('cp "$RUNNER_TEMP/app/Kaeso-$VERSION.dmg" "$assets/"');
  const publish = release.indexOf("--draft=false");
  assert.ok(collect > 0 && publish > collect, "the disk image is collected before the release is published");
  // A draft made by hand keeps its appcast.xml instead of the latest release's.
  assert.ok(release.indexOf("grep -qxF appcast.xml") < release.indexOf("gh release download --repo"));
  const recovery = workflow.slice(workflow.indexOf("\n  publish-recovered-0-8-0:"));
  const uploads = workflow.split("\n").filter((line) => line.includes("gh release upload"));
  assert.equal(uploads.length, 2);
  assert.ok(release.includes(uploads[0]) && recovery.includes(uploads[1]));
  assert.ok(release.indexOf(uploads[0]) < publish, "a normal draft receives its assets before it is published");
});

test("recovery keeps the verified Mac files on the original draft and checks all uploaded assets before publication", () => {
  const workflow = readFileSync(join(here, "..", ".github", "workflows", "release.yml"), "utf8");
  const recovery = workflow.slice(workflow.indexOf("\n  publish-recovered-0-8-0:"));
  assert.match(recovery, /needs: attest-recovered-0-8-0/);
  const draft = recovery.indexOf("and .isDraft and");
  const dmg = recovery.search(/\.name == "Kaeso-[0-9.]+\.dmg" and \.digest/);
  const appcast = recovery.indexOf('.name == "appcast.xml" and .digest');
  const upload = recovery.indexOf("gh release upload");
  const match = recovery.indexOf('"sha256:$digest"');
  const publish = recovery.indexOf("--draft=false");
  assert.ok(draft > 0 && dmg > draft && appcast > dmg && upload > appcast && match > upload && publish > match);
  assert.doesNotMatch(recovery, /gh release create/);
});
