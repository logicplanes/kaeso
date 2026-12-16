import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { parse } from "yaml";

const read = (path) => parse(readFileSync(new URL(`../.github/${path}`, import.meta.url), "utf8"));
const release = read("workflows/release.yml");
const cli = read("workflows/cli.yml");
const node = read("actions/node/action.yml");

const steps = (workflow) => Object.entries(workflow.jobs).flatMap(([job, { steps = [] }]) => steps.map((step) => ({ job, step })));
const action = (step) => (step.uses ?? "").split("@")[0];
const CACHES = new Set(["actions/cache", "actions/cache/restore", "Swatinem/rust-cache", "./.github/actions/python"]);

// A cache that a run of dev wrote is restored on prod, so a release would build and sign what that run left there.
test("no release job restores a cache that another run could have written", () => {
  for (const { job, step } of steps(release)) {
    const uses = action(step);
    assert.ok(!CACHES.has(uses), `${job} restores a cache with ${uses}`);
    if (uses === "actions/setup-node") {
      assert.equal(step.with?.["package-manager-cache"], false, `${job}: setup-node keeps its package manager cache off`);
      assert.equal(step.with?.cache, undefined, `${job}: setup-node names no cache`);
    }
    if (uses === "./.github/actions/node") {
      assert.equal(step.with?.cache, false, `${job}: the Node.js workspace action restores nothing`);
      assert.equal(step.with?.playwright, undefined, `${job}: no cached browser`);
    }
    if (uses === "docker/build-push-action") {
      assert.equal(step.with?.["no-cache"], true, `${job}: the image builds without Docker's cache`);
      assert.equal(step.with?.["cache-from"], undefined, `${job}: the image takes no cache from elsewhere`);
    }
  }
});

test("the kaeso command's build restores its Rust cache only outside a release", () => {
  const called = Object.values(release.jobs).find((job) => job.uses === "./.github/workflows/cli.yml");
  assert.ok(called?.with?.version, "the release hands cli.yml its version");
  for (const { job, step } of steps(cli)) {
    if (action(step) === "Swatinem/rust-cache") assert.equal(step.if, "inputs.version == ''", `${job}: rust-cache only without a version`);
    if (action(step) === "actions/setup-node") assert.equal(step.with?.["package-manager-cache"], false, `${job}: setup-node keeps its cache off`);
  }
});

test("the Node.js workspace action restores no store and no libraries when the cache is off", () => {
  const setup = node.runs.steps.find((step) => action(step) === "actions/setup-node");
  assert.equal(setup.with.cache, "${{ inputs.cache == 'true' && 'pnpm' || '' }}");
  assert.equal(setup.with["package-manager-cache"], "${{ inputs.cache == 'true' }}");
  const libraries = node.runs.steps.find((step) => step.id === "built");
  assert.equal(action(libraries), "actions/cache");
  assert.match(libraries.if, /inputs\.cache == 'true'/);
  const build = node.runs.steps.find((step) => step.run === "pnpm build:packages");
  assert.match(build.if, /steps\.built\.outputs\.cache-hit != 'true'/, "without the cache the libraries are built");
});
