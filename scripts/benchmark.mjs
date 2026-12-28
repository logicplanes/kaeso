import { execFileSync } from "node:child_process";
import { readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export const VERSION = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;
const COMMIT = /^[0-9a-f]{40}$/;

export const THRESHOLD = 0.1;
// On a machine this busy a new stream's first byte mostly waits for a processor, up to three times as long in one run of a
// release as in the next.
const FULL_FROM = 0.95;
const MAX_FILE_BYTES = 8 * 1024 * 1024;

function parseVersion(text) {
  const m = VERSION.exec(text);
  if (!m) return null;
  return { core: [Number(m[1]), Number(m[2]), Number(m[3])], pre: m[4] ? m[4].split(".") : [] };
}

function comparePre(a, b) {
  if (!a.length || !b.length) return b.length - a.length;
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    if (a[i] === undefined) return -1;
    if (b[i] === undefined) return 1;
    const an = /^\d+$/.test(a[i]);
    const bn = /^\d+$/.test(b[i]);
    if (an && bn && Number(a[i]) !== Number(b[i])) return Number(a[i]) - Number(b[i]);
    if (an !== bn) return an ? -1 : 1;
    if (a[i] !== b[i]) return a[i] < b[i] ? -1 : 1;
  }
  return 0;
}

export function compareVersions(a, b) {
  const x = parseVersion(a);
  const y = parseVersion(b);
  if (!x || !y) throw new Error(`${x ? b : a} is not a version like 1.4.0 or 1.4.0-rc.1`);
  for (let i = 0; i < 3; i++) if (x.core[i] !== y.core[i]) return x.core[i] - y.core[i];
  return comparePre(x.pre, y.pre);
}

// A release is measured against the newest release before it: a pre-release against any, a release only against releases.
export function previousRelease(version, tags) {
  const stable = parseVersion(version)?.pre.length === 0;
  return (
    tags
      .filter((tag) => tag.startsWith("v") && VERSION.test(tag.slice(1)))
      .map((tag) => tag.slice(1))
      .filter((v) => compareVersions(v, version) < 0 && (!stable || parseVersion(v).pre.length === 0))
      .sort(compareVersions)
      .at(-1) ?? null
  );
}

// release.json names the commit the Release workflow ran on: the tag's parent when the tag is the "Release <version>" commit on top of it.
export function checkRelease({ version, release, manifest, tag }) {
  if (release.tagName !== `v${version}`) throw new Error(`the release of ${version} is tagged ${release.tagName}, not v${version}`);
  if (release.isDraft) throw new Error(`v${version} is still a draft`);
  if (manifest.version !== version) throw new Error(`release.json of v${version} is for ${manifest.version}`);
  if (!COMMIT.test(tag.commit)) throw new Error(`v${version} doesn't point at a commit`);
  const source = tag.subject === `Release ${version}` ? tag.parent : tag.commit;
  if (manifest.commit !== source) throw new Error(`release.json of v${version} names ${manifest.commit}, but the tag v${version} is built from ${source}`);
  return tag.commit;
}

const IMAGE = "ghcr.io/logicplanes/kaeso-gateway";

// The image installs of a release run, by the digest its release.json names.
export function gatewayImage(manifest) {
  const gateway = manifest.images?.gateway;
  if (gateway?.name !== IMAGE || !/^sha256:[0-9a-f]{64}$/.test(gateway?.digest ?? "")) {
    throw new Error(
      `release.json of ${plain(manifest.version, 40)} names no gateway image of ${IMAGE} by its digest, so there is nothing published to measure`,
    );
  }
  return `${gateway.name}@${gateway.digest}`;
}

const per = (n) => n.toLocaleString("en-US");

function streamsMetrics(size) {
  const at = ["streams", { streams: size }];
  const scenario = `${per(size)} streams`;
  return [
    { scenario, name: "Overhead p50", path: [...at, "overhead_ms", "p50"], unit: "ms", better: "lower" },
    // Of single new streams while all of them are open. The streams' own time while they open at once is in each run's
    // report, not here: it differs by a quarter from run to run of one release.
    {
      scenario,
      name: "Added time to first byte p50, all open",
      path: [...at, "new_stream_added_ttfb_ms", "p50"],
      load: [...at, "machine_busy"],
      unit: "ms",
      better: "lower",
    },
    { scenario, name: "Machine busy, all open", path: [...at, "machine_busy"], unit: "share", better: "lower" },
    { scenario, name: "Gateway CPU per stream", path: [...at, "gateway_cpu_us_per_stream"], unit: "us", better: "lower" },
    { scenario, name: "Memory per open stream", path: [...at, "memory", "per_open_stream_bytes"], unit: "bytes", better: "lower" },
    { scenario, name: "Peak memory", path: [...at, "memory", "peak_bytes"], unit: "bytes", better: "lower" },
  ];
}

export function metrics(streamSizes) {
  return [
    { scenario: "Baseline", name: "Requests/s", path: ["baseline", "requests_per_second"], unit: "rate", better: "higher" },
    { scenario: "Baseline", name: "Overhead p50", path: ["baseline", "overhead_ms", "p50"], unit: "ms", better: "lower" },
    { scenario: "Baseline", name: "Overhead p99", path: ["baseline", "overhead_ms", "p99"], unit: "ms", better: "lower" },
    { scenario: "Baseline", name: "Added latency p50", path: ["baseline", "added_latency_ms", "p50"], unit: "ms", better: "lower" },
    { scenario: "Baseline", name: "Gateway CPU per request", path: ["baseline", "gateway_cpu_us_per_request"], unit: "us", better: "lower" },
    ...streamSizes.flatMap(streamsMetrics),
    {
      scenario: "Cancellation",
      name: "Disconnect to upstream closed p50",
      path: ["cancellation", "disconnect_to_upstream_close_ms", "p50"],
      unit: "ms",
      better: "lower",
    },
    {
      scenario: "Cancellation",
      name: "Disconnect to upstream closed p99",
      path: ["cancellation", "disconnect_to_upstream_close_ms", "p99"],
      unit: "ms",
      better: "lower",
    },
    { scenario: "Slow clients", name: "Growth per stream", path: ["slow_clients", "growth_per_stream_bytes"], unit: "bytes", better: "lower" },
    { scenario: "Slow clients", name: "Overhead p50", path: ["slow_clients", "healthy_overhead_ms", "p50"], unit: "ms", better: "lower" },
    { scenario: "Mixed", name: "Requests/s", path: ["mixed", "baseline", "requests_per_second"], unit: "rate", better: "higher" },
    { scenario: "Mixed", name: "Overhead p99", path: ["mixed", "baseline", "overhead_ms", "p99"], unit: "ms", better: "lower" },
    { scenario: "MCP portal", name: "Calls/s", path: ["portal", "requests_per_second"], unit: "rate", better: "higher" },
    { scenario: "MCP portal", name: "Overhead p50", path: ["portal", "overhead_ms", "p50"], unit: "ms", better: "lower" },
    { scenario: "MCP portal", name: "Gateway CPU per call", path: ["portal", "gateway_cpu_us_per_request"], unit: "us", better: "lower" },
    { scenario: "Agent session", name: "Overhead p50, back to back", path: ["agent", "back_to_back", "overhead_ms", "p50"], unit: "ms", better: "lower" },
    { scenario: "Agent session", name: "Overhead p50, paced", path: ["agent", "paced", "overhead_ms", "p50"], unit: "ms", better: "lower" },
    { scenario: "Agent session", name: "Overhead p50, after a pause", path: ["agent", "after_a_pause", "overhead_ms", "p50"], unit: "ms", better: "lower" },
    { scenario: "Agent session", name: "Overhead p50, late turn", path: ["agent", "large", "back_to_back", "overhead_ms", "p50"], unit: "ms", better: "lower" },
    { scenario: "Built-in rules", name: "Scanned", path: ["masking", "megabytes_per_second"], unit: "mbps", better: "higher" },
  ];
}

export function valueAt(results, path) {
  let at = results;
  for (const step of path) {
    if (at === null || typeof at !== "object") return null;
    at = typeof step === "string" ? at[step] : Array.isArray(at) ? at.find((item) => item?.streams === step.streams) : undefined;
  }
  return typeof at === "number" && Number.isFinite(at) ? at : null;
}

export function median(values) {
  if (!values.length) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

const spread = (runs) => Math.max(...runs) - Math.min(...runs);

// Worse by more than the threshold and by more than either release's runs differ among themselves, and every run of the
// new release worse than every run of the one before.
export function judge(metric, base, next, threshold = THRESHOLD) {
  const b = median(base);
  const n = median(next);
  if (b === null || n === null) return { baseline: b, version: n, change: null, regression: false };
  const change = b === 0 ? null : (n - b) / Math.abs(b);
  const worse = metric.better === "lower" ? (x, y) => x > y : (x, y) => x < y;
  const apart = metric.better === "lower" ? Math.min(...next) > Math.max(...base) : Math.max(...next) < Math.min(...base);
  const beyondNoise = Math.abs(n - b) > Math.max(spread(base), spread(next));
  const regression = change !== null && worse(n, b) && Math.abs(change) > threshold && apart && beyondNoise;
  return { baseline: b, version: n, change, regression };
}

// Text from the machine goes into Markdown and JSON others read, so it keeps only plain characters.
export function plain(text, max = 120) {
  if (typeof text !== "string" && typeof text !== "number") return "unknown";
  const cleaned = String(text)
    .replace(/[^A-Za-z0-9 .,:;()@/+_-]/g, " ")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, max);
  return cleaned || "unknown";
}

function finite(value) {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

// A run counts when its report comes from the build it should; a failed check is named but keeps its numbers.
function checkRun(run, side) {
  const problems = [];
  const report = run.report && typeof run.report === "object" && run.report.results && typeof run.report.results === "object" ? run.report : null;
  if (!report) return { counts: false, problems: [run.exit === 0 ? "wrote no report" : `exited with ${run.exit ?? "no code"} and wrote no report`] };
  const commit = String(report.kaeso?.commit ?? "");
  const own = report.kaeso?.version === side.version && commit.length >= 7 && side.commit.startsWith(commit);
  if (!own) problems.push(`reports ${plain(report.kaeso?.version, 40)} at ${plain(commit, 40)} instead of ${side.version} at ${side.commit.slice(0, 12)}`);
  for (const check of Array.isArray(report.results.checks) ? report.results.checks : []) {
    if (check?.passed !== true) problems.push(`failed the check "${plain(check?.name, 80)}" in ${plain(check?.scenario, 40)}`);
  }
  if (run.exit !== 0 && problems.length === 0) problems.push(`exited with ${run.exit ?? "no code"}`);
  return { counts: own, problems };
}

export function compare({ plan, machine, runs, threshold = THRESHOLD }) {
  const sides = { version: { version: plan.version, commit: plan.versionCommit }, baseline: { version: plan.baseline, commit: plan.baselineCommit } };
  const checked = runs.map((run) => ({ ...run, ...checkRun(run, sides[run.side]) }));
  const usable = (side) => checked.filter((run) => run.side === side && run.counts);
  const first = usable("version")[0] ?? usable("baseline")[0];
  const sizes = Array.isArray(first?.report.parameters?.stream_sizes) ? first.report.parameters.stream_sizes.filter(Number.isInteger) : [];
  const measured = (side, path) =>
    usable(side)
      .map((run) => valueAt(run.report.results, path))
      .filter((v) => v !== null);
  // Only when both releases fill the machine: one that fills it alone has become slower and stays judged.
  const full = (load) => load !== undefined && ["baseline", "version"].every((side) => (median(measured(side, load)) ?? 0) >= FULL_FROM);
  const rows = metrics(sizes).flatMap((metric) => {
    const base = measured("baseline", metric.path);
    const next = measured("version", metric.path);
    if (!base.length && !next.length) return [];
    return [
      {
        scenario: metric.scenario,
        name: metric.name,
        unit: metric.unit,
        better: metric.better,
        runs: { baseline: base, version: next },
        ...judge(metric, base, next, threshold),
        ...(full(metric.load) ? { regression: false, machine_full: true } : {}),
      },
    ];
  });
  const reported = first?.report.machine ?? {};
  return {
    schema: 1,
    version: plan.version,
    baseline: plan.baseline,
    commits: { version: plan.versionCommit, baseline: plan.baselineCommit },
    profile: plain(first?.report.kaeso?.profile ?? "unknown", 20),
    ...(plan.images ? { images: { version: plan.images.version, baseline: plan.images.baseline }, driver: plain(plan.driver, 40) } : {}),
    complete: usable("version").length > 0 && usable("baseline").length > 0,
    threshold,
    ...(rows.some((row) => row.unit === "share") ? { full_from: FULL_FROM } : {}),
    order: checked.map((run) => run.side),
    machine: {
      size: plain(machine.size, 40),
      region: plain(machine.region, 40),
      image: plain(machine.image, 80),
      cpu: plain(machine.cpu ?? reported.cpu),
      cores: finite(machine.cores ?? reported.cores),
      memory_bytes: finite(machine.memory_bytes ?? reported.memory_bytes),
      kernel: plain(machine.kernel, 80),
      os: plain(machine.os ?? reported.os, 80),
      docker: plain(machine.docker, 40),
    },
    parameters: first?.report.parameters ?? null,
    runs: checked.map((run) => ({ side: run.side, round: run.round, exit: run.exit, counted: run.counts, problems: run.problems })),
    metrics: rows,
    regressions: rows.filter((row) => row.regression).map((row) => `${row.scenario}: ${row.name}`),
  };
}

function formatMs(v) {
  const a = Math.abs(v);
  if (a >= 100) return `${v.toFixed(0)} ms`;
  if (a >= 10) return `${v.toFixed(1)} ms`;
  if (a >= 1) return `${v.toFixed(2)} ms`;
  return formatUs(v * 1000);
}

function formatUs(v) {
  const a = Math.abs(v);
  if (a >= 1000) return formatMs(v / 1000);
  if (a >= 10) return `${v.toFixed(0)} µs`;
  return `${v.toFixed(1)} µs`;
}

function formatBytes(v) {
  const a = Math.abs(v);
  if (a >= 1024 ** 3) return `${(v / 1024 ** 3).toFixed(1)} GiB`;
  if (a >= 1024 ** 2) return `${(v / 1024 ** 2).toFixed(1)} MiB`;
  return `${(v / 1024).toFixed(1)} KiB`;
}

export function format(value, unit) {
  if (value === null || value === undefined) return "n/a";
  if (unit === "ms") return formatMs(value);
  if (unit === "us") return formatUs(value);
  if (unit === "bytes") return formatBytes(value);
  if (unit === "mbps") return `${value.toFixed(1)} MiB/s`;
  if (unit === "share") return `${(value * 100).toFixed(1)} %`;
  return value >= 100 ? per(Math.round(value)) : value.toFixed(1);
}

function withRange(row, side) {
  const runs = row.runs[side];
  const middle = format(row[side], row.unit);
  return runs.length > 1 ? `${middle} (${format(Math.min(...runs), row.unit)} to ${format(Math.max(...runs), row.unit)})` : middle;
}

function formatChange(change) {
  if (change === null) return "n/a";
  const pct = change * 100;
  return `${pct > 0 ? "+" : pct < 0 ? "−" : "±"}${Math.abs(pct).toFixed(1)} %`;
}

function mark(row) {
  if (row.machine_full) return "machine full, not judged";
  return row.regression ? "regression" : "";
}

export function markdown(b) {
  const m = b.machine;
  const rounds = b.order.filter((side) => side === "version").length;
  const lines = [
    `## Kaeso ${b.version} against ${b.baseline}`,
    "",
    `${b.images ? "The published gateway images of both releases" : "Both releases"} ran on one droplet in one run, ${rounds} times each in turn (${b.order.map((side) => b[side]).join(", ")}), each run on fresh databases. The table shows the median of each release's runs and, in brackets, the lowest and the highest. A change is a regression when it is more than ${Math.round(b.threshold * 100)} % worse, larger than either release's runs differ among themselves, and every run of ${b.version} is worse than every run of ${b.baseline}.${b.full_from ? ` The time to first byte isn't judged where the machine was at least ${Math.round(b.full_from * 100)} % busy with both releases: it then says how long work waits for a processor.` : ""}`,
    "",
    "| | |",
    "| --- | --- |",
    `| Builds | ${b.version} at \`${b.commits.version.slice(0, 12)}\`, ${b.baseline} at \`${b.commits.baseline.slice(0, 12)}\`, ${b.profile} profile |`,
    ...(b.images
      ? [
          `| Images | ${b.version} \`${b.images.version}\`, ${b.baseline} \`${b.images.baseline}\` |`,
          `| Load | one \`kaeso-bench\` for both, at \`${b.driver.slice(0, 12)}\` |`,
        ]
      : []),
    `| Droplet | ${m.size} in ${m.region}, ${m.image} |`,
    `| Machine | ${m.cpu}, ${m.cores ?? "n/a"} cores, ${m.memory_bytes ? formatBytes(m.memory_bytes) : "n/a"} memory |`,
    `| System | ${m.os}, kernel ${m.kernel}, Docker ${m.docker} |`,
    "",
    `| Scenario | Number | ${b.baseline} | ${b.version} | Change | |`,
    "| --- | --- | --- | --- | --- | --- |",
    ...b.metrics.map(
      (row) => `| ${row.scenario} | ${row.name} | ${withRange(row, "baseline")} | ${withRange(row, "version")} | ${formatChange(row.change)} | ${mark(row)} |`,
    ),
    "",
  ];
  lines.push(
    b.regressions.length
      ? `**${b.regressions.length} regression${b.regressions.length === 1 ? "" : "s"} past ${Math.round(b.threshold * 100)} %:** ${b.regressions.join("; ")}.`
      : `No regression past ${Math.round(b.threshold * 100)} %.`,
  );
  const unjudged = b.metrics.filter((row) => row.machine_full);
  if (unjudged.length) {
    lines.push(
      "",
      `Not judged, because both releases filled the machine: ${unjudged.map((row) => `${row.scenario}: ${row.name} (${formatChange(row.change)})`).join("; ")}.`,
    );
  }
  const troubled = b.runs.filter((run) => run.problems.length);
  if (troubled.length) {
    lines.push("", "Runs with problems:", "");
    for (const run of troubled) lines.push(`- ${b[run.side]}, round ${run.round}${run.counted ? "" : " (not counted)"}: ${run.problems.join("; ")}`);
  }
  return `${lines.join("\n")}\n`;
}

function readJson(path) {
  const size = statSync(path).size;
  if (size > MAX_FILE_BYTES) throw new Error(`${path} is ${size} bytes, more than a benchmark writes`);
  return JSON.parse(readFileSync(path, "utf8"));
}

// Each round starts with the release the round before ended with, so whatever the machine does on a
// schedule or after a run can't always land on the same release.
export function sideOrder(rounds) {
  return Array.from({ length: rounds }, (_, i) => (i % 2 ? ["baseline", "version"] : ["version", "baseline"])).flat();
}

// The order run.sh ran the sides in; a plan without one ran them A B A B.
export function runOrder(plan) {
  const rounds = Number.isInteger(plan.rounds) ? plan.rounds : 0;
  const order = plan.order;
  const valid =
    Array.isArray(order) &&
    order.length === rounds * 2 &&
    Array.from({ length: rounds }, (_, i) => order.slice(2 * i, 2 * i + 2)).every((pair) => pair.includes("version") && pair.includes("baseline"));
  return valid ? [...order] : Array.from({ length: rounds }, () => ["version", "baseline"]).flat();
}

function readRuns(dir, plan) {
  const runs = [];
  const ran = { version: 0, baseline: 0 };
  for (const side of runOrder(plan)) {
    const round = ++ran[side];
    const at = join(dir, `${side}-${round}`);
    let exit = null;
    let report = null;
    try {
      exit = Number.parseInt(readFileSync(join(at, "exit"), "utf8").trim(), 10);
    } catch {
      exit = null;
    }
    try {
      report = readJson(join(at, "report.json"));
    } catch {
      report = null;
    }
    runs.push({ side, round, exit: Number.isInteger(exit) ? exit : null, report });
  }
  return runs;
}

function git(dir, ...args) {
  return execFileSync("git", ["-C", dir, ...args], { encoding: "utf8" }).trim();
}

function options(args) {
  const out = {};
  for (let i = 0; i < args.length; i += 2) {
    if (!args[i].startsWith("--") || args[i + 1] === undefined) throw new Error(`expected --name value pairs, got ${args[i]}`);
    out[args[i].slice(2)] = args[i + 1];
  }
  return out;
}

function main([command, ...rest]) {
  const o = options(rest);
  switch (command) {
    case "previous": {
      const tags = readFileSync(o.tags, "utf8")
        .split("\n")
        .map((line) =>
          line
            .trim()
            .split(/\s+/)
            .at(-1)
            ?.replace(/^refs\/tags\//, "")
            .replace(/\^\{\}$/, ""),
        )
        .filter(Boolean);
      const baseline = previousRelease(o.version, tags);
      if (!baseline) throw new Error(`no release before ${plain(o.version, 40)} to compare it with`);
      console.log(baseline);
      break;
    }
    case "source": {
      if (!VERSION.test(o.version ?? "")) throw new Error(`${plain(o.version, 40)} is not a version like 1.4.0 or 1.4.0-rc.1`);
      const tag = {
        commit: git(o.dir, "rev-parse", "HEAD^{commit}"),
        subject: git(o.dir, "log", "-1", "--format=%s"),
        parent: git(o.dir, "rev-parse", "HEAD^"),
      };
      console.log(checkRelease({ version: o.version, release: { tagName: `v${o.version}`, isDraft: false }, manifest: readJson(o.manifest), tag }));
      break;
    }
    case "image": {
      console.log(gatewayImage(readJson(o.manifest)));
      break;
    }
    case "order": {
      const rounds = Number(o.rounds);
      if (!Number.isInteger(rounds) || rounds < 1 || rounds > 9) throw new Error(`${plain(o.rounds, 10)} is not a number of rounds from 1 to 9`);
      console.log(JSON.stringify(sideOrder(rounds)));
      break;
    }
    case "report": {
      const plan = readJson(o.plan);
      const benchmark = compare({ plan, machine: readJson(o.machine), runs: readRuns(o.runs, plan) });
      writeFileSync(join(o.out, "benchmark.json"), `${JSON.stringify(benchmark, null, 1)}\n`);
      writeFileSync(join(o.out, "benchmark.md"), markdown(benchmark));
      if (!benchmark.complete) throw new Error("a release has no run that counts, so there is no comparison");
      break;
    }
    default:
      throw new Error("usage: benchmark.mjs previous|source|image|order|report --name value …");
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(`::error::${error.message}`);
    process.exit(1);
  }
}
