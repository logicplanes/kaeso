// Starts the jobs of a finished workflow run again that GitHub gave up on because no machine took them:
//   node scripts/unstarted-jobs.mjs <run id> [--dry-run]
// Needs GH_TOKEN and GITHUB_REPOSITORY. A run in which anything else went wrong stays as it is.
import { execFileSync } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";

export const LIMIT = 6;
export const PATIENCE = 210;
const UNSTARTED = /not acquired by Runner/i;
const FINE = new Set(["success", "skipped", "neutral"]);
// CI's last job only reports that another job didn't pass; in a release it is a job of the Checks.
const isVerdict = (job) => /(^| \/ )CI$/.test(job.name) && job.conclusion === "failure";

/** What to do about a finished run: its `jobs`, the messages GitHub left on each, and the newest run of its branch and event. */
function decide({ run, jobs, messages, newest }) {
  if (run.status !== "completed") return { again: false, why: "the run isn't finished" };
  // A run that starts again takes the place of a newer one in its concurrency group, and cancels it.
  if (newest !== run.id) return { again: false, why: `run ${newest} is newer` };
  const bad = jobs.filter((job) => !FINE.has(job.conclusion) && !isVerdict(job));
  if (bad.length === 0) return { again: false, why: "every job passed or was skipped" };
  const other = bad.filter((job) => job.steps.length > 0 || !messages(job).some((message) => UNSTARTED.test(message)));
  if (other.length > 0) return { again: false, why: `not for want of a machine: ${other.map((job) => job.name).join(", ")}` };
  return { again: true, why: `no machine took ${bad.map((job) => job.name).join(", ")}` };
}

/**
 * Starts them again, waits for the end and looks again, up to LIMIT times, since a run that GitHub's own token starts
 * again starts no workflow when it ends. Waits for PATIENCE pauses in all: a release can wait for an approval for hours.
 */
export async function startAgain(id, { github, pause, log }) {
  let run = await github.run(id);
  let pauses = 0;
  for (let round = 0; ; round++) {
    const jobs = await github.jobs(run);
    const messages = new Map();
    for (const job of jobs) {
      if (!FINE.has(job.conclusion) && job.steps.length === 0) messages.set(job.id, await github.messages(job));
    }
    const { again, why } = decide({ run, jobs, messages: (job) => messages.get(job.id) ?? [], newest: await github.newest(run) });
    const attempt = run.run_attempt;
    if (!again) return log(`Attempt ${attempt} stays as it is: ${why}.`);
    if (round === LIMIT) return log(`Attempt ${attempt} stays as it is: ${why}, and it was started again ${LIMIT} times.`);
    log(`Attempt ${attempt} starts again: ${why}.`);
    await github.again(run);
    do {
      if (pauses++ === PATIENCE) return log(`Attempt ${attempt + 1} isn't finished, and nothing waits for it any longer.`);
      await pause();
      // GitHub not answering once is no reason to stop waiting.
      run = await github.run(id).catch(() => run);
    } while (run.status !== "completed" || run.run_attempt === attempt);
  }
}

function api(repository) {
  const gh = async (...args) => {
    for (let left = 4; ; left--) {
      try {
        return execFileSync("gh", ["api", ...args], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
      } catch (error) {
        if (left === 0) throw error;
        await sleep(5_000);
      }
    }
  };
  const get = async (path) => JSON.parse(await gh(`repos/${repository}/${path}`));
  return {
    run: (id) => get(`actions/runs/${id}`),
    // More at once takes GitHub longer than the ten seconds it gives itself, once a run was started again.
    jobs: async (run) =>
      (await gh("--paginate", `repos/${repository}/actions/runs/${run.id}/attempts/${run.run_attempt}/jobs?per_page=30`, "--jq", ".jobs[] | tojson"))
        .split("\n")
        .filter(Boolean)
        .map((line) => JSON.parse(line)),
    messages: async (job) => (await get(`check-runs/${job.id}/annotations`)).map((annotation) => annotation.message),
    newest: async (run) => {
      const query = new URLSearchParams({ branch: run.head_branch, event: run.event, per_page: "1" });
      return (await get(`actions/workflows/${run.workflow_id}/runs?${query}`)).workflow_runs[0].id;
    },
    again: (run) => execFileSync("gh", ["api", "--method", "POST", `repos/${repository}/actions/runs/${run.id}/rerun-failed-jobs`]),
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [id, flag] = process.argv.slice(2);
  if (!/^\d+$/.test(id ?? "")) throw new Error("usage: node scripts/unstarted-jobs.mjs <run id> [--dry-run]");
  const github = api(process.env.GITHUB_REPOSITORY);
  const dry = flag === "--dry-run";
  await startAgain(id, {
    github: dry ? { ...github, again: () => process.exit(0) } : github,
    pause: () => sleep(60_000),
    log: (line) => console.log(line),
  });
}
