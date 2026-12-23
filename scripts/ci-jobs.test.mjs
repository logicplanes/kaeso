import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { matchesGlob } from "node:path";
import { parse } from "yaml";

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8");
const { jobs } = parse(read(".github/workflows/ci.yml"));
const filters = parse(jobs.changes.steps.find((step) => step.id === "filter").with.filters);
const covers = (area, file) => filters[area].some((pattern) => matchesGlob(file, pattern));
const needsOf = (id) => [jobs[id].needs ?? []].flat();
const areasOf = (id) => [...(jobs[id].if ?? "").matchAll(/needs\.changes\.outputs\.([\w-]+) == 'true'/g)].map(([, area]) => area);

/** The workspace crates a crate is built from, itself included; its tests' own (dev) dependencies aren't among them. */
function builtFrom(crate, manifest = `crates/${crate}/Cargo.toml`) {
  const sections = read(manifest).split(/^\[/m);
  const names = sections
    .filter((section) => /^(target\..*\.)?(build-)?dependencies\]/.test(section))
    .flatMap((section) => [...section.matchAll(/^(kaeso-[\w-]+)\s*[=.]/gm)].map(([, name]) => name));
  return [...new Set([crate, ...names.flatMap((name) => builtFrom(name))])];
}

test("every crate the kaeso command and the app for Windows and Linux are built from runs their jobs", () => {
  const command = builtFrom("kaeso-cli");
  assert.ok(command.includes("kaeso-instances") && command.includes("kaeso-crypto"), command.join());
  for (const crate of [...command, "kaeso-notices"]) assert.ok(covers("cli", `crates/${crate}/src/lib.rs`), `cli: ${crate}`);
  const [, ...app] = builtFrom("kaeso-desktop", "apps/desktop-windows-linux/src-tauri/Cargo.toml");
  assert.ok(app.includes("kaeso-instances"), app.join());
  for (const crate of [...app, "kaeso-notices"]) assert.ok(covers("desktop-windows-linux", `crates/${crate}/src/lib.rs`), `app: ${crate}`);
});

test("the scripts that pack them run their jobs too", () => {
  const imports = (file) => [file, ...[...read(file).matchAll(/from "\.\/([\w-]+\.mjs)"/g)].flatMap(([, name]) => imports(`scripts/${name}`))];
  for (const file of imports("scripts/cli-release.mjs")) assert.ok(covers("cli", file), file);
  for (const file of ["scripts/notices.mjs", "scripts/desktop-update.mjs"]) assert.ok(covers("desktop-windows-linux", file), file);
});

test("a job that takes a Mac runs when a workflow it is defined in changes", () => {
  const macs = (file) => /runs-on: (xcode|macos)|^\s+(runner|os): .*macos/m.test(read(file));
  assert.ok(macs(".github/workflows/ci.yml") && macs(".github/workflows/cli.yml"));
  for (const id of ["test-cli", "cli-downloads", "desktop"]) {
    const [area] = areasOf(id);
    assert.ok(covers(area, ".github/workflows/ci.yml"), id);
  }
  assert.ok(covers("cli", ".github/workflows/cli.yml"));
});

// GitHub skips a job when one it needs was skipped, and CI passes with skipped jobs.
test("a job whose area changed is never skipped because one it needs was", () => {
  for (const id of Object.keys(jobs)) {
    if (/always\(\)|cancelled\(\)/.test(jobs[id].if ?? "")) continue;
    for (const area of areasOf(id)) {
      for (const needed of needsOf(id)) {
        if (needed === "changes") continue;
        for (const pattern of filters[area]) {
          const file = pattern.replaceAll("**", "some/file").replaceAll("*", "some");
          assert.ok(
            areasOf(needed).some((other) => covers(other, file)),
            `${id} runs for ${pattern}, but ${needed}, which it needs, doesn't`,
          );
        }
      }
    }
  }
});

test("CI waits for every job but the ones that only report", () => {
  const waited = new Set(needsOf("ci"));
  const missing = Object.keys(jobs).filter((id) => id !== "ci" && !waited.has(id));
  assert.deepEqual(
    missing,
    Object.keys(jobs).filter((id) => /-report$/.test(id)),
  );
});

// Which areas each job belongs to. A job that reads the wrong one is skipped, and CI passes without it.
const AREAS = {
  "rust-lint": ["rust"],
  "test-kpp": ["rust"],
  "test-cli": ["cli"],
  "cli-downloads": ["cli"],
  msrv: ["rust"],
  "published-crates": ["rust"],
  "test-gateway": ["rust"],
  "coverage-gateway": ["rust"],
  "repository-tooling": ["rust", "node", "deploy", "repository"],
  "rust-dependencies": ["rust"],
  advisories: ["advisories"],
  "sdk-conformance": ["rust"],
  "sdk-e2e": ["rust"],
  "image-gateway": ["rust", "console", "deploy"],
  "image-mock": ["rust", "console", "deploy"],
  "image-updater": ["rust", "console", "deploy"],
  "image-console": ["rust", "console", "deploy"],
  install: ["rust", "console", "deploy"],
  kubernetes: ["rust", "console", "deploy"],
  "node-checks": ["node", "repository"],
  "node-test": ["node"],
  "node-test-ui": ["node"],
  "node-test-console": ["console"],
  "node-coverage-console": ["console"],
  "node-build": ["node"],
  "e2e-console": ["rust", "console", "deploy"],
  "e2e-docs": ["docs"],
  "e2e-showcase": ["showcase"],
  desktop: ["desktop"],
  "desktop-linux": ["desktop-windows-linux"],
  "desktop-windows": ["desktop-windows-linux"],
};
const ON_DEV = "github.event_name == 'push' && github.ref == 'refs/heads/dev'";
const CONDITIONS = {
  changes: undefined,
  repository: undefined,
  "fuzz-runs": `needs.changes.outputs.fuzz == 'true' && !(${ON_DEV})`,
  "image-pull-request-cache": ON_DEV,
  "e2e-console-report": "always() && needs.e2e-console.result == 'failure'",
  "e2e-showcase-report": "always() && needs.e2e-showcase.result == 'failure'",
  ci: "always()",
  ...Object.fromEntries(Object.entries(AREAS).map(([id, areas]) => [id, areas.map((area) => `needs.changes.outputs.${area} == 'true'`).join(" || ")])),
};

test("every job runs for its own areas, and nothing else can skip it", () => {
  assert.deepEqual(Object.fromEntries(Object.entries(jobs).map(([id, job]) => [id, job.if])), CONDITIONS);
});

test("pull requests and merge groups run the jobs of what they change; every other run, and one whose filter failed, runs all of them", () => {
  const filter = jobs.changes.steps.find((step) => step.id === "filter");
  assert.equal(filter.if, "(github.event_name == 'pull_request' || github.event_name == 'merge_group') && !inputs.all");
  assert.equal(filter.with.base, "${{ github.event.merge_group.base_ref }}");
  const onlyItsOwnWorkflow = ["cli", "desktop", "workflows"];
  for (const [area, output] of Object.entries(jobs.changes.outputs)) {
    const paths = [area, ...(onlyItsOwnWorkflow.includes(area) ? [] : ["workflows"])];
    assert.equal(output, `\${{ steps.filter.outcome != 'success' || ${paths.map((path) => `steps.filter.outputs.${path} == 'true'`).join(" || ")} }}`);
    assert.ok(filters[area], area);
  }
});

test("CI passes only when every job passed or was skipped, and the first two passed", () => {
  const { run } = jobs.ci.steps[0];
  const passes = (results) => {
    const needs = Object.fromEntries(needsOf("ci").map((id) => [id, { result: results[id] ?? "success", outputs: {} }]));
    return spawnSync("bash", ["-e", "-c", run], { env: { ...process.env, NEEDS: JSON.stringify(needs) } }).status === 0;
  };
  assert.ok(passes({}));
  assert.ok(passes({ desktop: "skipped" }));
  for (const result of ["failure", "cancelled"]) assert.ok(!passes({ desktop: result }), result);
  for (const id of ["changes", "repository"]) assert.ok(!passes({ [id]: "skipped" }), id);
});
