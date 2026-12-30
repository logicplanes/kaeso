import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { parse } from "yaml";

const { jobs } = parse(readFileSync(new URL("../.github/workflows/release.yml", import.meta.url), "utf8"));

const STATUS = /\b(success|failure|cancelled|always)\(\)/;
const needsOf = (id) => [jobs[id].needs ?? []].flat();
const ancestors = (id) => new Set(needsOf(id).flatMap((n) => [n, ...ancestors(n)]));

function holds(condition, needs) {
  const code = condition
    .replace(/^\$\{\{(.*)\}\}$/s, "$1")
    .replaceAll("needs.*.result", "Object.values(needs).map((n) => n.result)")
    .replace(/\bneeds\.([\w-]+)\./g, "needs['$1'].");
  return new Function("needs", "contains", "cancelled", `return (${code});`)(
    needs,
    (list, wanted) => list.includes(wanted),
    () => false,
  );
}

/**
 * How a release's jobs end by GitHub's rules: without a status function in its `if`, a job runs only when every job
 * before it, however far back, succeeded; `needs` in an `if` holds those too (https://github.com/actions/runner/issues/1540).
 * `ends` names the jobs that end otherwise once they run; one with `continue-on-error` counts as succeeded even then.
 */
function release({ signing, ends = {} }) {
  const run = {};
  const left = Object.keys(jobs);
  while (left.length) {
    const id = left.splice(
      left.findIndex((candidate) => needsOf(candidate).every((n) => run[n])),
      1,
    )[0];
    const condition = jobs[id].if;
    const needs = Object.fromEntries([...ancestors(id)].map((n) => [n, run[n]]));
    const wanted = condition === undefined || holds(condition, needs);
    const free = (condition !== undefined && STATUS.test(condition)) || [...ancestors(id)].every((n) => run[n].result === "success");
    const end = jobs[id]["continue-on-error"] ? "success" : (ends[id] ?? "success");
    const result = wanted && free ? end : "skipped";
    run[id] = { result, outputs: id === "app-for-mac-signing" && result === "success" ? { ready: String(signing) } : {} };
  }
  return Object.fromEntries(Object.entries(run).map(([id, { result }]) => [id, result]));
}

const mayFail = Object.keys(jobs).filter((id) => jobs[id]["continue-on-error"]);
const others = Object.keys(jobs).filter((id) => id !== "github-release" && id !== "app-for-mac" && !mayFail.includes(id));

test("only finding out which releases run beside a new one may fail in a release", () => {
  assert.deepEqual(mayFail, ["side-by-side"]);
  assert.equal(release({ signing: true, ends: { "side-by-side": "failure" } })["github-release"], "success");
});

test("a job that may fail ends itself before GitHub does, which would cancel it and with it the release", () => {
  for (const id of mayFail) {
    const minutes = jobs[id].steps.flatMap((step) => [...(step.run ?? "").matchAll(/\btimeout (?:--kill-after \d+s )?(\d+)m\b/g)]).map(([, m]) => Number(m));
    assert.equal(minutes.length, 1, id);
    assert.ok(minutes[0] <= jobs[id]["timeout-minutes"] - 10, `${id}: ${minutes[0]} of ${jobs[id]["timeout-minutes"]} minutes`);
  }
});

test("a release without the secrets of the app for Mac asks for no Mac to find that out, and is published", () => {
  assert.match(jobs["app-for-mac-signing"]["runs-on"], /^ubuntu-/);
  const run = release({ signing: false });
  assert.equal(run["app-for-mac"], "skipped");
  assert.equal(run["attest-app-for-mac"], "success");
  assert.equal(run["github-release"], "success");
});

test("a release with the secrets builds the app for Mac and is published with it", () => {
  const run = release({ signing: true });
  assert.deepEqual(
    Object.entries(run).filter(([, result]) => result !== "success"),
    [],
  );
});

test("the app for Mac brings along the command the release publishes", () => {
  const downloads = (id) => jobs[id].steps.filter((step) => step.with?.["artifact-ids"]?.includes("needs.cli.outputs.downloads-artifact-id"));
  assert.ok(needsOf("app-for-mac").includes("cli"));
  const [published] = downloads("github-release");
  const [bundled] = downloads("app-for-mac");
  assert.equal(bundled.with["artifact-ids"], published.with["artifact-ids"]);
  const build = jobs["app-for-mac"].steps.find((step) => step.run?.includes("scripts/package.sh"));
  assert.equal(build.env.KAESO_CLI, bundled.with.path);
});

test("the GitHub release names every job it needs, since a skipped one doesn't stop it by itself", () => {
  const named = [...jobs["github-release"].if.matchAll(/needs\.([\w-]+)\.result == 'success'/g)].map(([, id]) => id);
  assert.deepEqual(named, needsOf("github-release"));
});

test("nothing is published when the app for Mac fails or never gets a Mac", () => {
  for (const end of ["failure", "cancelled"]) {
    const run = release({ signing: true, ends: { "app-for-mac": end } });
    assert.equal(run["attest-app-for-mac"], "skipped", end);
    assert.equal(run["github-release"], "skipped", end);
  }
});

test("nothing is published when any other job of the release fails or is cancelled, with the app for Mac or without", () => {
  for (const signing of [true, false]) {
    for (const id of others) {
      for (const end of ["failure", "cancelled"]) {
        if (!ancestors("github-release").has(id)) continue;
        assert.equal(release({ signing, ends: { [id]: end } })["github-release"], "skipped", `${id}: ${end}, secrets: ${signing}`);
      }
    }
  }
});
