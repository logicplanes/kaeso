import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { LOGO_HOSTS, REGISTRY, checkFiles, checkNotice, loadRegistry, pathStrings, root, scan, sha256, validate } from "./brand-assets.mjs";

const registry = loadRegistry();
const notice = readFileSync(join(root, "NOTICE.md"), "utf8");

const shipped = () => ({
  id: "example-mark",
  kind: "source-mark",
  owner: "Example",
  product: "Example API",
  rightsHolder: "Example, Inc.",
  contexts: ["interface"],
  uses: [{ module: "source", key: "example", context: "interface", sha256: "a".repeat(64) }],
  source: { description: "The owner's site icon.", retrieved: "2026-12-10" },
  modifications: [],
  trademark: { status: "statutory-basis", basis: "Art. 14(1)(c) EUTMR, § 23 Abs. 1 Nr. 3 MarkenG." },
  copyright: { status: "no-protection-assessed", originality: "simple", basis: "A single letter." },
  contract: { status: "no-restriction-found", basis: "The terms only reserve rights." },
  distribution: { status: "included", basis: "Cleared.", downstream: "Kaeso's basis only.", geography: "worldwide" },
  permission: { state: "not-needed" },
  fallback: "provider-icon",
  verified: "2026-12-10",
  nextReview: "2027-06-10",
  maintainer: "owner@example.com",
  questions: [],
});
const held = () => ({
  ...shipped(),
  id: "example-held",
  uses: [],
  copyright: { status: "pending-review", originality: "pictorial", basis: "An illustration without a licence." },
  distribution: { status: "excluded", basis: "Held back.", downstream: "Not distributed.", geography: "worldwide" },
  permission: { state: "drafted", channel: "email" },
  restore: { commit: "0123abc", file: "packages/ui/src/components/kaeso/provider-marks.ts", keys: ["example"] },
  fingerprints: [sha256("M1 2h3v4z")],
});
const problems = (...assets) => validate({ version: 1, reviewed: "2026-12-10", assets });

test("the repository's registry is valid, its files are as assessed and NOTICE.md credits what ships", () => {
  assert.deepEqual(validate(registry), []);
  assert.deepEqual(checkFiles(registry), []);
  assert.deepEqual(checkNotice(registry, notice), []);
});

test("no tracked file draws a held-back mark or loads a logo from another site", () => {
  const skip = new Set([REGISTRY, "scripts/brand-assets.mjs", "scripts/brand-assets.test.mjs", "BRAND_ASSETS.md", "NOTICE.md", "CHANGELOG.md"]);
  const files = execFileSync("git", ["ls-files", "-z"], { cwd: root, encoding: "utf8" })
    .split("\0")
    .filter((file) => file && !skip.has(file))
    .map((file) => join(root, file));
  assert.deepEqual(scan(registry, files), []);
});

test("an asset that clears every question may ship", () => {
  assert.deepEqual(problems(shipped(), held()), []);
});

test("a trade mark limitation is no basis for the artwork's copyright", () => {
  const asset = shipped();
  asset.copyright = { status: "no-protection-assessed", originality: "simple", basis: "Covered by § 23 MarkenG." };
  assert.match(problems(asset).join("\n"), /copyright\.basis cites trade mark law/);
});

test("an asset ships only when copyright, contract and permission each clear", () => {
  const pending = shipped();
  pending.copyright = { status: "pending-review", originality: "pictorial", basis: "An illustration." };
  assert.match(problems(pending).join("\n"), /ships while its copyright status is pending-review/);

  const bound = shipped();
  bound.contract = { status: "restricts", basis: "The terms forbid the logo.", terms: "https://example.com/terms" };
  assert.match(problems(bound).join("\n"), /terms that may bind the maintainer restrict it/);
  bound.permission = { state: "granted", evidence: "private:example-2026-12" };
  assert.deepEqual(problems(bound), []);

  const denied = shipped();
  denied.permission = { state: "denied", evidence: "private:example-2026-12" };
  assert.match(problems(denied).join("\n"), /ships although permission was denied/);
});

test("a provider's, model maker's or client's mark ships only with its owner's permission on record", () => {
  for (const kind of ["provider-mark", "model-maker-mark", "client-mark"]) {
    const asset = { ...shipped(), kind };
    asset.permission = { state: "drafted", channel: "email" };
    assert.match(problems(asset).join("\n"), new RegExp(`a ${kind} ships only with its owner's permission on record`));
    asset.permission = { state: "granted", evidence: "private:example-2026-12" };
    assert.deepEqual(problems(asset), []);
  }
  assert.deepEqual(problems(shipped()), []);
});

test("a permission record names no address", () => {
  const asset = held();
  asset.permission = { state: "drafted", channel: "legal@example.com" };
  assert.match(problems(asset).join("\n"), /never an address/);
  asset.permission = { state: "granted", evidence: "a reply from owner@example.com" };
  assert.match(problems(asset).join("\n"), /never an address/);
});

test("promotional use needs the owner's own permission", () => {
  const asset = shipped();
  asset.contexts = ["interface", "promotional"];
  assert.match(problems(asset).join("\n"), /promotional use needs the owner's own permission/);
  asset.trademark = { status: "authorized-with-conditions", basis: "The owner's brand page allows it." };
  assert.deepEqual(problems(asset), []);
});

test("an open licence names its SPDX identifier and the notice it requires, and only licences Kaeso can pass on", () => {
  const asset = shipped();
  asset.copyright = { status: "open-license", originality: "pictorial", basis: "The owner's repository.", license: "AGPL-3.0-only" };
  const found = problems(asset).join("\n");
  assert.match(found, /not an open licence Kaeso can pass on/);
  assert.match(found, /copyright\.notice is missing/);
});

test("a held-back asset is drawn nowhere and keeps a way back", () => {
  const drawn = held();
  drawn.uses = shipped().uses;
  assert.match(problems(drawn).join("\n"), /must not be drawn anywhere/);

  const lost = held();
  delete lost.restore;
  delete lost.source.url;
  assert.match(problems(lost).join("\n"), /keeps a way back/);

  const unmarked = held();
  unmarked.fingerprints = [];
  assert.match(problems(unmarked).join("\n"), /keeps the sha256 of each of its paths/);
});

test("a use sits in a context the asset's rights cover, once", () => {
  const asset = shipped();
  asset.uses = [{ ...asset.uses[0], context: "promotional" }];
  assert.match(problems(asset).join("\n"), /used in the promotional context/);
  const twice = shipped();
  const again = { ...shipped(), id: "example-again" };
  assert.match(problems(twice, again).join("\n"), /listed by two assets/);
});

test("an answer from an owner is recorded only as a reference to it", () => {
  const asset = shipped();
  asset.permission = { state: "granted" };
  assert.match(problems(asset).join("\n"), /permission\.evidence must reference the written permission/);
});

test("finds a held-back drawing in code, in SVG and in a minified build, and logos loaded from logo services", () => {
  const path = "M1 2h3v4z";
  const files = {
    "/a.ts": `export const X = { d: "${path}" };`,
    "/b.svg": `<svg><path d="${path}"/></svg>`,
    "/c.js": `const e={d:"${path}",color:"x"};`,
    "/d.tsx": `<img src="https://${LOGO_HOSTS[0]}/example.com" />`,
    "/e.ts": `export const Y = "M1 2h3v5z";`,
  };
  const found = scan({ assets: [held()] }, Object.keys(files), (file) => files[file]);
  assert.equal(found.filter((p) => p.includes("example-held")).length, 3);
  assert.equal(found.filter((p) => p.includes(LOGO_HOSTS[0])).length, 1);
});

test("reads the path strings Kaeso's marks are written in", () => {
  assert.deepEqual(pathStrings(`d: "M0 0h1z", other: "Mistral", 'm4.7 15.9 4.7-2.6z', \`M2 2v2z\``), ["M0 0h1z", "m4.7 15.9 4.7-2.6z", "M2 2v2z"]);
});

test("NOTICE.md must credit what ships", () => {
  const asset = shipped();
  asset.owner = "Nobody Named Here";
  assert.match(checkNotice({ assets: [asset] }, notice).join("\n"), /doesn't name Nobody Named Here/);
  asset.owner = "OpenAI";
  asset.copyright = { status: "open-license", originality: "simple", basis: "x", license: "MIT", notice: "Copyright (c) Nobody" };
  assert.match(checkNotice({ assets: [asset] }, notice).join("\n"), /lacks the notice "Copyright \(c\) Nobody"/);
});

test("NOTICE.md credits the platforms the apps, images and chart name", () => {
  for (const credit of [
    "Apple, Mac, macOS and Apple silicon are trademarks of Apple Inc.",
    "Microsoft, Azure and Windows are trademarks of the Microsoft group of companies.",
    "Linux® is the registered trademark of Linus Torvalds",
    "Docker is a trademark or registered trademark of Docker, Inc.",
    "Helm is a trademark of The Linux Foundation.",
    "Kubernetes and OpenTelemetry are registered trademarks of The Linux Foundation.",
  ])
    assert.ok(notice.includes(credit), `NOTICE.md lacks "${credit}"`);
});
