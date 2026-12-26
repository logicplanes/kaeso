import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { CHECKSUMS, PACKAGING, TARGETS, archiveName, manifests } from "./cli-release.mjs";
import { FORMULA_PATH, publishFormula, publishToTap } from "./homebrew-tap.mjs";

const script = fileURLToPath(new URL("./homebrew-tap.mjs", import.meta.url));
const template = readFileSync(join(PACKAGING, "homebrew/kaeso.rb"), "utf8");

function folder(run) {
  const root = mkdtempSync(join(tmpdir(), "kaeso-homebrew-tap-"));
  try {
    return run(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

// The checksums are of the target names, so the fixture is the renderer's output and not a release's hashes.
function built(root, version) {
  const assets = join(root, `assets-${version}`);
  mkdirSync(assets);
  writeFileSync(
    join(assets, CHECKSUMS),
    TARGETS.map((target) => `${createHash("sha256").update(`${version}\n${target}`).digest("hex")}  ${archiveName(version, target)}\n`).join(""),
  );
  const out = join(root, `manifests-${version}`);
  manifests({ version, date: "2026-03-04", assets, out });
  const path = join(out, "homebrew/kaeso.rb");
  return { path, bytes: readFileSync(path), text: readFileSync(path, "utf8") };
}

function run(args) {
  return spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
}

test("the built formula becomes the formula Homebrew loads, a prerelease leaves the stable one, and the same bytes are a no-op", () =>
  folder((root) => {
    const stable = built(root, "3.4.6");
    assert.equal(stable.text.includes("{{"), false);
    assert.match(stable.text, /version "3\.4\.6"/);
    const tap = join(root, "tap");

    const published = publishToTap(tap, { formula: stable.text, prerelease: false });
    assert.equal(published.action, "publish");
    assert.equal(published.path, FORMULA_PATH);
    assert.equal(published.formula, stable.text);
    assert.deepEqual(readFileSync(join(tap, "Formula/kaeso.rb")), stable.bytes);

    const again = publishFormula({ formula: stable.text, prerelease: false, current: readFileSync(join(tap, FORMULA_PATH), "utf8") });
    assert.equal(again.action, "skip");
    assert.equal(again.reason, "the tap already has this formula");
    const kept = publishToTap(tap, { formula: stable.text, prerelease: false });
    assert.equal(kept.action, "skip");
    assert.deepEqual(readFileSync(join(tap, FORMULA_PATH)), stable.bytes);

    const next = built(root, "3.5.0");
    assert.notEqual(next.text, stable.text);
    const prerelease = publishToTap(tap, { formula: next.text, prerelease: true });
    assert.equal(prerelease.action, "skip");
    assert.equal(prerelease.reason, "a prerelease does not replace the stable formula");
    assert.deepEqual(readFileSync(join(tap, FORMULA_PATH)), stable.bytes);
    assert.equal(publishToTap(join(root, "empty"), { formula: next.text, prerelease: true }).action, "skip");
    assert.equal(existsSync(join(root, "empty", FORMULA_PATH)), false);

    const replaced = publishToTap(tap, { formula: next.text, prerelease: false });
    assert.equal(replaced.action, "publish");
    assert.deepEqual(readFileSync(join(tap, FORMULA_PATH)), next.bytes);
  }));

test("a formula that still holds {{ is refused, and the command the workflow runs writes the built bytes", () =>
  folder((root) => {
    assert.match(template, /\{\{/);
    assert.throws(() => publishFormula({ formula: template, prerelease: false, current: null }), /\{\{/);
    assert.throws(() => publishFormula({ formula: template, prerelease: true, current: "class Kaeso < Formula\nend\n" }), /\{\{/);

    const stable = built(root, "3.4.6");
    const tap = join(root, "tap");
    mkdirSync(tap);
    const first = run(["publish", stable.path, tap, "false"]);
    assert.equal(first.status, 0, first.stderr);
    assert.match(first.stdout, /^publish Formula\/kaeso\.rb\n$/);
    assert.deepEqual(readFileSync(join(tap, "Formula/kaeso.rb")), stable.bytes);

    const second = run(["publish", stable.path, tap, "false"]);
    assert.equal(second.status, 0, second.stderr);
    assert.match(second.stdout, /^skip: the tap already has this formula\n$/);
    assert.deepEqual(readFileSync(join(tap, "Formula/kaeso.rb")), stable.bytes);

    const next = built(root, "3.5.0-rc.1");
    const held = run(["publish", next.path, tap, "true"]);
    assert.equal(held.status, 0, held.stderr);
    assert.match(held.stdout, /^skip: a prerelease does not replace the stable formula\n$/);
    assert.deepEqual(readFileSync(join(tap, "Formula/kaeso.rb")), stable.bytes);

    const unfilled = join(root, "unfilled.rb");
    writeFileSync(unfilled, template);
    const refused = run(["publish", unfilled, tap, "false"]);
    assert.equal(refused.status, 1);
    assert.match(refused.stderr, /homebrew-tap: the built formula still holds \{\{/);
    assert.deepEqual(readFileSync(join(tap, "Formula/kaeso.rb")), stable.bytes);
  }));

test("Release publishes the built formula only after the GitHub release, with the tap deploy key", () => {
  const workflow = readFileSync(new URL("../.github/workflows/release.yml", import.meta.url), "utf8");
  const start = workflow.indexOf("\n  homebrew:\n");
  assert.ok(start > workflow.indexOf("\n  github-release:\n"));
  const job = workflow.slice(start);
  assert.match(job, /needs: \[validate, github-release\]/);
  assert.match(job, /needs\.github-release\.result == 'success'/);
  assert.doesNotMatch(job, /\n {4}environment:/);
  assert.match(job, /node scripts\/homebrew-tap\.mjs publish "\$built" "\$RUNNER_TEMP\/tap" "\$PRERELEASE"/);
  assert.match(job, /kaeso-cli-\$\{VERSION\}-package-manifests\/homebrew\/kaeso\.rb/);
  assert.match(job, /kaeso-cli-\$\{VERSION\}-package-manifests\.tar\.gz/);
  assert.match(job, /secrets\.HOMEBREW_TAP_DEPLOY_KEY/);
});
