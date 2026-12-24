import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { createRequire } from "node:module";
import { matchesGlob } from "node:path";
import { test } from "node:test";
import { parse } from "yaml";
import { dockerfileInputs } from "../.github/scripts/image-files.mjs";

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), "utf8");
const { jobs } = parse(read(".github/workflows/ci.yml"));
const filters = Object.fromEntries(
  Object.entries(parse(jobs.changes.steps.find((step) => step.id === "filter").with.filters)).map(([area, patterns]) => [area, patterns.flat()]),
);
const covers = (area, file) => filters[area].some((pattern) => matchesGlob(file, pattern));
const needsOf = (id) => [jobs[id].needs ?? []].flat();
const areasOf = (id) => [...(jobs[id].if ?? "").matchAll(/needs\.changes\.outputs\.([\w-]+) == 'true'/g)].map(([, area]) => area);

/** The workspace crates a crate is built from, itself included; its tests' own (dev) dependencies only when asked for. */
function builtFrom(crate, manifest = `crates/${crate}/Cargo.toml`, tests = false) {
  const sections = read(manifest).split(/^\[/m);
  const names = sections
    .filter((section) => (tests ? /^(target\..*\.)?(build-|dev-)?dependencies\]/ : /^(target\..*\.)?(build-)?dependencies\]/).test(section))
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

test("the published crates and what tests them run their jobs", () => {
  for (const crate of builtFrom("kaeso-codecs")) assert.ok(covers("kpp", `crates/${crate}/src/lib.rs`), crate);
  for (const crate of builtFrom("kpp-conformance"))
    assert.ok(covers("kpp", `crates/${crate}/src/lib.rs`) || covers("conformance", `crates/${crate}/src/lib.rs`), crate);
  for (const suite of ["conformance", "sdk", "mcp"]) assert.ok(covers(suite === "conformance" ? "conformance" : "sdk", `e2e/${suite}/conftest.py`), suite);
  for (const area of ["conformance", "sdk", "deploy"]) assert.ok(covers(area, "e2e/requirements.txt"), area);
});

// Files that tests of another part read: whoever changes one has to run them.
const READ_BY = {
  gateway: [
    "apps/console/src/api/gateway-errors.ts",
    "apps/console/src/i18n/locales/en/errors.json",
    "apps/console/src/test/fixtures/providers.json",
    "deploy/compose.yaml",
    "deploy/console/edge.Caddyfile",
    "deploy/kaeso.example.toml",
    "openapi.json",
  ],
  kpp: ["apps/docs/content/de/development/kpp/cross-format.md"],
  console: [
    "crates/kaeso-core/src/notifications/snapshots/kaeso_core__notifications__tests__notifications_reference.snap",
    "crates/kaeso-server/src/platform/audit.rs",
    "crates/kaeso-server/tests/server/fixtures/sources/http-example.json",
  ],
  deploy: ["crates/kaeso-cli/packaging/install.sh", "apps/console/public/favicon.svg", "apps/console/vite.config.ts"],
  ui: ["crates/kaeso-core/data/kpmr.json", "crates/kaeso-core/src/servers.rs"],
};

test("a file that another part's tests read runs them", () => {
  for (const [area, files] of Object.entries(READ_BY))
    for (const file of files) {
      assert.ok(existsSync(new URL(`../${file}`, import.meta.url)), file);
      assert.ok(covers(area, file), `${area}: ${file}`);
    }
});

test("every crate runs the Rust checks, and all but the command's own the gateway's jobs; the MCP view the UI library writes runs neither", () => {
  // GitHub's filter matches with picomatch, these tests with minimatch: both have to read the patterns alike.
  const pnpm = new URL("../node_modules/.pnpm/", import.meta.url);
  const picomatch = createRequire(import.meta.url)(
    new URL(`${readdirSync(pnpm).find((name) => name.startsWith("picomatch@"))}/node_modules/picomatch`, pnpm).pathname,
  );
  const matchers = Object.fromEntries(["rust", "gateway"].map((area) => [area, filters[area].map((pattern) => picomatch(pattern, { dot: true }))]));
  const both = (area, file) => {
    const found = covers(area, file);
    assert.equal(
      found,
      matchers[area].some((matches) => matches(file)),
      `${area}: ${file}`,
    );
    return found;
  };
  const tracked = spawnSync("git", ["ls-files", "crates"], { cwd: new URL("..", import.meta.url), encoding: "utf8", maxBuffer: 1 << 28 })
    .stdout.trim()
    .split("\n");
  assert.ok(tracked.length > 1000);
  const view = "crates/kaeso-server/assets/mcp-stats.html";
  assert.deepEqual(
    tracked.filter((file) => !both("rust", file)),
    [view],
  );
  const others = new Set(tracked.filter((file) => file !== view && !both("gateway", file)).map((file) => file.split("/").slice(0, 2).join("/")));
  const commandOnly = ["kaeso-cli", "kaeso-instances", "kaeso-setup"];
  assert.deepEqual([...others].sort(), ["crates/AGENTS.md", "crates/CLAUDE.md", ...commandOnly.map((crate) => `crates/${crate}`)]);
  for (const binary of ["kaeso-instance", "kaeso-updater", "kaeso-testkit", "kaeso-bench"])
    for (const crate of builtFrom(binary, undefined, true)) assert.ok(!commandOnly.includes(crate), `${binary} is built from ${crate}`);
});

test("the tests that read the documentation and the console run where Test gateway doesn't, by names that exist", () => {
  const step = jobs["repository-tooling"].steps.at(-1);
  assert.equal(step.if, "${{ !cancelled() && needs.changes.outputs.gateway != 'true' }}");
  assert.deepEqual(step.run.trim().split("\n"), [
    "cargo test --locked -p kaeso-cli -p kaeso-instances -p kaeso-setup",
    "cargo test --locked -p kaeso-core --test supported_providers",
    "cargo test --locked -p kaeso-mail --lib right_names::",
  ]);
  assert.match(read("crates/kaeso-cli/src/resources/api_paths.rs"), /#\[test\]/);
  assert.match(read("crates/kaeso-core/tests/supported_providers.rs"), /#\[test\]/);
  assert.match(read("crates/kaeso-mail/src/right_names.rs"), /mod tests \{/);
});

test("no crate the kaeso command is built from has code for one processor", () => {
  const found = spawnSync(
    "git",
    ["grep", "-lE", "target_arch|target_pointer_width|core::arch|std::arch", "--", ...builtFrom("kaeso-cli").map((crate) => `crates/${crate}`)],
    {
      cwd: new URL("..", import.meta.url),
      encoding: "utf8",
    },
  );
  assert.equal(found.stdout, "", "name these files in the cli-targets area, so every archive is built when they change");
});

test("an image is taken from the cache only when nothing it is built from changed", () => {
  const workflow = ".github/workflows/ci.yml";
  const gateway = dockerfileInputs("gateway", read("deploy/gateway.Dockerfile.dockerignore"));
  for (const file of ["crates", "Cargo.lock", ".sqlx", "deploy/gateway.Dockerfile", "deploy/gateway.Dockerfile.dockerignore", workflow])
    assert.ok(gateway.includes(file), file);
  assert.ok(dockerfileInputs("updater", read("deploy/updater.Dockerfile.dockerignore")).includes("deploy/updater.Dockerfile"));
  assert.throws(() => dockerfileInputs("x", "!crates\n"), /leave everything out first/);
  assert.throws(() => dockerfileInputs("x", "*\n!crates/*.rs\n"), /by name/);
  const keys = (id) =>
    jobs[id].steps.filter((step) => step.uses?.startsWith("actions/cache@")).map((step) => step.with.key.replace(/steps\.files\.outputs\.\w+/, "hash"));
  const images = ["gateway", "mock", "updater"];
  assert.deepEqual(
    keys("image-pull-request-cache"),
    images.map((name) => `image-${name}-pr-\${{ hash }}`),
  );
  for (const name of images) {
    assert.deepEqual(keys(`image-${name}`), [`image-${name}-pr-\${{ hash }}`]);
    const built = jobs[`image-${name}`].steps.filter((step) => step.id === "files" || step.id === "built");
    assert.deepEqual(
      built.map((step) => step.if),
      ["env.PROFILE == 'pr'", "env.PROFILE == 'pr'"],
      "dev and a release build their own",
    );
    const file = (id) => jobs[id].steps.find((step) => step.with?.outputs?.endsWith(`/${name}.tar`)).with.file;
    assert.equal(file(`image-${name}`), file("image-pull-request-cache"));
    const hashed = file(`image-${name}`).replace(/^deploy\/(\w+)\.Dockerfile$/, "$1");
    assert.ok(built[0].run.includes(`image-files.mjs ${hashed})`), name);
  }
});

test("a workflow that CI is made of runs CI's jobs", () => {
  const called = Object.values(jobs).flatMap((job) => (job.uses ? [job.uses.replace(/^\.\//, "")] : []));
  assert.deepEqual(called.sort(), [".github/workflows/cli.yml", ".github/workflows/fuzz.yml"]);
  for (const file of [".github/workflows/ci.yml", ".github/actions/node/action.yml", ".github/scripts/image-files.mjs"])
    assert.ok(covers("pipeline", file), file);
  assert.ok(covers("cli", called[0]) && covers("fuzz", called[1]));
  for (const file of [...called, ".github/workflows/release.yml"]) assert.ok(covers("workflows", file) && covers("node", file), file);
});

test("a run on dev goes to its end, and a push to a pull request replaces the run before it", () => {
  const { concurrency } = parse(read(".github/workflows/ci.yml"));
  assert.equal(concurrency["cancel-in-progress"], "${{ github.event_name == 'pull_request' }}");
});

test("a job that takes a Mac runs when a workflow it is defined in changes", () => {
  const macs = (file) => /runs-on: (xcode|macos)|^\s+(runner|os): .*macos/m.test(read(file));
  assert.ok(macs(".github/workflows/ci.yml") && macs(".github/workflows/cli.yml"));
  for (const file of ["ci.yml", "cli.yml"]) assert.ok(covers("cli-targets", `.github/workflows/${file}`), file);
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
  "test-kpp": ["kpp"],
  "test-cli": ["cli"],
  "cli-downloads": ["cli"],
  msrv: ["kpp"],
  "published-crates": ["kpp"],
  "test-gateway": ["gateway"],
  "coverage-gateway": ["gateway"],
  "repository-tooling": ["rust", "node", "deploy", "repository"],
  "rust-dependencies": ["dependencies"],
  advisories: ["advisories"],
  "sdk-conformance": ["kpp", "conformance"],
  "sdk-e2e": ["gateway", "sdk"],
  "image-gateway": ["gateway", "console", "deploy"],
  "image-mock": ["gateway", "deploy"],
  "image-updater": ["gateway", "deploy"],
  "image-console": ["gateway", "console", "deploy"],
  install: ["gateway", "deploy"],
  kubernetes: ["gateway", "deploy"],
  "node-checks": ["node", "repository"],
  "node-test": ["node"],
  "node-test-ui": ["ui"],
  "node-test-console": ["console"],
  "node-coverage-console": ["console"],
  "node-build": ["node"],
  "e2e-console": ["gateway", "console"],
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
  const onlyItsOwnWorkflow = ["cli", "cli-targets", "desktop"];
  for (const [area, output] of Object.entries(jobs.changes.outputs)) {
    const paths = [area, ...(onlyItsOwnWorkflow.includes(area) ? [] : ["pipeline"])];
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
