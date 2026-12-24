import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { parse } from "yaml";
import { LIMIT, PATIENCE, startAgain } from "./unstarted-jobs.mjs";

const NO_MACHINE = ["The job was not acquired by Runner of type hosted even after multiple attempts"];
const STEPS = [{ name: "Set up job" }];
const passed = { id: 1, name: "Rust checks", conclusion: "success", steps: STEPS };
const skipped = { id: 2, name: "App for Mac", conclusion: "skipped", steps: [] };
const unstarted = { id: 3, name: "Test CLI (macos-15-intel)", conclusion: "cancelled", steps: [], said: NO_MACHINE };
const verdict = { id: 4, name: "CI", conclusion: "failure", steps: STEPS };
const failed = { id: 5, name: "Install test", conclusion: "failure", steps: STEPS };

/** A run whose attempts end one after another with the given jobs; `newest` is the newest run of its branch. */
async function play(attempts, { newest = 7, slow = 0, outages = 0 } = {}) {
  const lines = [];
  let attempt = 1;
  let unfinished = 0;
  let again = 0;
  await startAgain("7", {
    github: {
      run: async () => {
        if (again > 0 && outages-- > 0) throw new Error("502");
        return { id: 7, run_attempt: attempt, status: unfinished-- > 0 ? "in_progress" : "completed" };
      },
      jobs: async (run) => attempts[run.run_attempt - 1],
      messages: async (job) => job.said ?? [],
      newest: async () => newest,
      again: async () => {
        again++;
        attempt++;
        unfinished = slow;
      },
    },
    pause: async () => {},
    log: (line) => lines.push(line),
  });
  return { again, last: lines.at(-1) };
}

test("a run that failed only for want of a machine starts again until it passes", async () => {
  const run = await play(
    [
      [passed, skipped, unstarted, verdict],
      [passed, skipped, unstarted, verdict],
      [passed, skipped],
    ],
    { slow: 20 },
  );
  assert.equal(run.again, 2);
  assert.match(run.last, /Attempt 3 stays as it is: every job passed or was skipped/);
});

test("in a release, CI is one of the Checks", async () => {
  const jobs = [passed, { ...unstarted, name: "Checks / Test CLI (macos-15-intel)" }, { ...verdict, name: "Checks / CI" }];
  assert.equal((await play([jobs, [passed]])).again, 1);
});

test("GitHub not answering for a while doesn't end the wait", async () => {
  assert.equal((await play([[unstarted, verdict], [unstarted, verdict], [passed]], { slow: 2, outages: 3 })).again, 2);
});

test("it gives up after a few times", async () => {
  const run = await play(Array(LIMIT + 1).fill([unstarted, verdict]));
  assert.equal(run.again, LIMIT);
  assert.match(run.last, new RegExp(`started again ${LIMIT} times`));
});

test("it doesn't wait for ever for a run that never ends", async () => {
  const run = await play([[unstarted, verdict]], { slow: PATIENCE + 1 });
  assert.equal(run.again, 1);
  assert.match(run.last, /isn't finished/);
});

test("a run in which anything else went wrong stays as it is", async () => {
  const cancelled = { ...unstarted, id: 6, name: "Test KPP" };
  for (const other of [
    failed,
    { ...cancelled, steps: STEPS },
    { ...cancelled, said: ["The run was canceled by @owner."] },
    { ...cancelled, said: ["Canceling since a higher priority waiting request for ci-1-pull_request exists"] },
    { ...cancelled, said: [] },
  ]) {
    const run = await play([[unstarted, other, verdict]]);
    assert.equal(run.again, 0, JSON.stringify(other));
    assert.match(run.last, new RegExp(`not for want of a machine: ${other.name}`));
  }
});

test("CI alone failing is a failure like any other when nothing was without a machine", async () => {
  assert.equal((await play([[passed, verdict]])).again, 0);
});

test("a run with a newer one beside it stays as it is, since starting it again would cancel the newer one", async () => {
  const run = await play([[unstarted, verdict]], { newest: 8 });
  assert.equal(run.again, 0);
  assert.match(run.last, /run 8 is newer/);
});

test("the workflow listens to workflows that exist, and the job outlasts the script's patience", () => {
  const read = (file) => parse(readFileSync(new URL(`../.github/workflows/${file}`, import.meta.url), "utf8"));
  const workflow = read("unstarted-jobs.yml");
  assert.deepEqual(workflow.on.workflow_run.workflows, [read("ci.yml").name, read("release.yml").name, read("arm-macs.yml").name]);
  assert.ok(workflow.jobs["start-again"]["timeout-minutes"] > PATIENCE);
});
