import { execFileSync } from "node:child_process";
import { readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export const VERSION = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;
const COMMIT = /^[0-9a-f]{40}$/;
const IPV4 = /^(?:(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\.){3}(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)$/;
const SSH_PUBLIC = /^ssh-ed25519 [A-Za-z0-9+/]+={0,2}$/;
const SSH_PRIVATE = /^-----BEGIN OPENSSH PRIVATE KEY-----\n[A-Za-z0-9+/=\n]+\n-----END OPENSSH PRIVATE KEY-----$/;
const SLUG = /^[a-z0-9][a-z0-9-]{0,62}$/;

export const TAG = "kaeso-bench";
export const THRESHOLD = 0.1;
export const LIFETIME_HOURS = 3;
export const USER = "bench";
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

// A droplet costs money, so a run with one goes ahead only for Release on prod as it first ran, or for a repository admin;
// write access, which is enough to start a workflow or re-run a job, isn't.
export function mayCreateDroplet({ repository, workflowRef, attempt, permission }) {
  if (workflowRef === `${repository}/.github/workflows/release.yml@refs/heads/prod` && attempt === 1) return true;
  return permission?.role_name === "admin" && permission?.permission === "admin";
}

const per = (n) => n.toLocaleString("en-US");

function streamsMetrics(size) {
  const at = ["streams", { streams: size }];
  const scenario = `${per(size)} streams`;
  return [
    { scenario, name: "Overhead p50", path: [...at, "overhead_ms", "p50"], unit: "ms", better: "lower" },
    { scenario, name: "Added time to first byte p50", path: [...at, "added_ttfb_ms", "p50"], unit: "ms", better: "lower" },
    { scenario, name: "Added time to first byte p99", path: [...at, "added_ttfb_ms", "p99"], unit: "ms", better: "lower" },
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

// Worse by more than the threshold, and every run of the new release worse than every run of the one before.
export function judge(metric, base, next, threshold = THRESHOLD) {
  const b = median(base);
  const n = median(next);
  if (b === null || n === null) return { baseline: b, version: n, change: null, regression: false };
  const change = b === 0 ? null : (n - b) / Math.abs(b);
  const worse = metric.better === "lower" ? (x, y) => x > y : (x, y) => x < y;
  const apart = metric.better === "lower" ? Math.min(...next) > Math.max(...base) : Math.max(...next) < Math.min(...base);
  const regression = change !== null && worse(n, b) && Math.abs(change) > threshold && apart;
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
  const rows = metrics(sizes).flatMap((metric) => {
    const base = usable("baseline")
      .map((run) => valueAt(run.report.results, metric.path))
      .filter((v) => v !== null);
    const next = usable("version")
      .map((run) => valueAt(run.report.results, metric.path))
      .filter((v) => v !== null);
    if (!base.length && !next.length) return [];
    return [
      {
        scenario: metric.scenario,
        name: metric.name,
        unit: metric.unit,
        better: metric.better,
        runs: { baseline: base, version: next },
        ...judge(metric, base, next, threshold),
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
    complete: usable("version").length > 0 && usable("baseline").length > 0,
    threshold,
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
  return value >= 100 ? per(Math.round(value)) : value.toFixed(1);
}

function formatChange(change) {
  if (change === null) return "n/a";
  const pct = change * 100;
  return `${pct > 0 ? "+" : pct < 0 ? "−" : "±"}${Math.abs(pct).toFixed(1)} %`;
}

export function markdown(b) {
  const m = b.machine;
  const rounds = b.order.filter((side) => side === "version").length;
  const lines = [
    `## Kaeso ${b.version} against ${b.baseline}`,
    "",
    `Both releases ran on one droplet in one run, ${rounds} times each in turn (${b.order.map((side) => b[side]).join(", ")}), each run on fresh databases. The table shows the median of each release's runs; a change is a regression when it is more than ${Math.round(b.threshold * 100)} % worse and every run of ${b.version} is worse than every run of ${b.baseline}.`,
    "",
    "| | |",
    "| --- | --- |",
    `| Builds | ${b.version} at \`${b.commits.version.slice(0, 12)}\`, ${b.baseline} at \`${b.commits.baseline.slice(0, 12)}\`, ${b.profile} profile |`,
    `| Droplet | ${m.size} in ${m.region}, ${m.image} |`,
    `| Machine | ${m.cpu}, ${m.cores ?? "n/a"} cores, ${m.memory_bytes ? formatBytes(m.memory_bytes) : "n/a"} memory |`,
    `| System | ${m.os}, kernel ${m.kernel}, Docker ${m.docker} |`,
    "",
    `| Scenario | Number | ${b.baseline} | ${b.version} | Change | |`,
    "| --- | --- | --- | --- | --- | --- |",
    ...b.metrics.map(
      (row) =>
        `| ${row.scenario} | ${row.name} | ${format(row.baseline, row.unit)} | ${format(row.version, row.unit)} | ${formatChange(row.change)} | ${row.regression ? "regression" : ""} |`,
    ),
    "",
  ];
  lines.push(
    b.regressions.length
      ? `**${b.regressions.length} regression${b.regressions.length === 1 ? "" : "s"} past ${Math.round(b.threshold * 100)} %:** ${b.regressions.join("; ")}.`
      : `No regression past ${Math.round(b.threshold * 100)} %.`,
  );
  const troubled = b.runs.filter((run) => run.problems.length);
  if (troubled.length) {
    lines.push("", "Runs with problems:", "");
    for (const run of troubled) lines.push(`- ${b[run.side]}, round ${run.round}${run.counted ? "" : " (not counted)"}: ${run.problems.join("; ")}`);
  }
  return `${lines.join("\n")}\n`;
}

function numbers(list) {
  return Array.isArray(list) ? list.map(finite).filter((v) => v !== null) : [];
}

// The published files come only from what this function keeps of the artifact's benchmark.json.
export function normalize(input, expectedVersion) {
  if (!VERSION.test(expectedVersion)) throw new Error(`${plain(expectedVersion, 40)} is not a version like 1.4.0 or 1.4.0-rc.1`);
  if (input?.schema !== 1) throw new Error("benchmark.json is not schema 1");
  if (input.version !== expectedVersion) throw new Error(`benchmark.json is for ${plain(input.version, 40)}, not ${expectedVersion}`);
  if (!VERSION.test(input.baseline ?? "")) throw new Error("benchmark.json names no baseline version");
  if (!COMMIT.test(input.commits?.version ?? "") || !COMMIT.test(input.commits?.baseline ?? "")) throw new Error("benchmark.json names no commits");
  if (input.complete !== true) throw new Error("benchmark.json lacks a counted run of one of the releases");
  const units = new Set(["ms", "us", "bytes", "rate", "mbps"]);
  const m = input.machine ?? {};
  const out = {
    schema: 1,
    version: input.version,
    baseline: input.baseline,
    commits: { version: input.commits.version, baseline: input.commits.baseline },
    profile: plain(input.profile, 20),
    complete: true,
    threshold: finite(input.threshold) ?? THRESHOLD,
    order: (Array.isArray(input.order) ? input.order : []).filter((side) => side === "version" || side === "baseline"),
    machine: {
      size: plain(m.size, 40),
      region: plain(m.region, 40),
      image: plain(m.image, 80),
      cpu: plain(m.cpu),
      cores: finite(m.cores),
      memory_bytes: finite(m.memory_bytes),
      kernel: plain(m.kernel, 80),
      os: plain(m.os, 80),
      docker: plain(m.docker, 40),
    },
    parameters: null,
    runs: (Array.isArray(input.runs) ? input.runs : []).map((run) => ({
      side: run?.side === "version" ? "version" : "baseline",
      round: finite(run?.round),
      exit: finite(run?.exit),
      counted: run?.counted === true,
      problems: (Array.isArray(run?.problems) ? run.problems : []).map((p) => plain(p, 200)),
    })),
    metrics: (Array.isArray(input.metrics) ? input.metrics : []).map((row) => ({
      scenario: plain(row?.scenario, 60),
      name: plain(row?.name, 80),
      unit: units.has(row?.unit) ? row.unit : "rate",
      better: row?.better === "higher" ? "higher" : "lower",
      runs: { baseline: numbers(row?.runs?.baseline), version: numbers(row?.runs?.version) },
      baseline: finite(row?.baseline),
      version: finite(row?.version),
      change: finite(row?.change),
      regression: row?.regression === true,
    })),
    regressions: [],
  };
  if (input.parameters && typeof input.parameters === "object") {
    out.parameters = Object.fromEntries(
      Object.entries(input.parameters)
        .filter(([key]) => /^[a-z_]{1,40}$/.test(key))
        .map(([key, value]) => [key, Array.isArray(value) ? numbers(value) : typeof value === "boolean" ? value : (finite(value) ?? plain(value, 60))]),
    );
  }
  out.regressions = out.metrics.filter((row) => row.regression).map((row) => `${row.scenario}: ${row.name}`);
  return out;
}

function sshKey(text, pattern, what) {
  const key = text.trim().split(/\s+/).slice(0, 2).join(" ");
  if (pattern === SSH_PRIVATE) {
    const armored = text.trim();
    if (!SSH_PRIVATE.test(armored)) throw new Error(`${what} is not an OpenSSH private key`);
    return armored;
  }
  if (!pattern.test(key)) throw new Error(`${what} is not an ssh-ed25519 public key`);
  return key;
}

// cloud-init user data: the droplet gets public keys, the host key this run made, and a firewall that lets only the runner in.
export function userData({ address, hostPrivate, hostPublic, clientPublic, hours = LIFETIME_HOURS }) {
  if (!IPV4.test(address)) throw new Error(`${plain(address, 60)} is not an IPv4 address`);
  if (!Number.isInteger(hours) || hours < 1 || hours > 6) throw new Error("the lifetime is 1 to 6 hours");
  const host = sshKey(hostPrivate, SSH_PRIVATE, "the host key");
  const hostPub = sshKey(hostPublic, SSH_PUBLIC, "the host's public key");
  const client = sshKey(clientPublic, SSH_PUBLIC, "the runner's public key");
  const indent = (text, n) =>
    text
      .split("\n")
      .map((line) => " ".repeat(n) + line)
      .join("\n");
  return `#cloud-config
bootcmd:
  - [systemd-run, --unit=kaeso-bench-power-off, --on-active=${hours}h, /usr/bin/systemctl, poweroff]
  - [ufw, default, deny, incoming]
  - [ufw, default, allow, outgoing]
  - [ufw, allow, proto, tcp, from, "${address}", to, any, port, "22"]
  - [ufw, --force, enable]
disable_root: true
ssh_pwauth: false
ssh_deletekeys: true
ssh_genkeytypes: []
ssh_keys:
  ed25519_private: |
${indent(host, 4)}
  ed25519_public: ${hostPub}
users:
  - name: ${USER}
    shell: /bin/bash
    lock_passwd: true
    ssh_authorized_keys:
      - ${client}
write_files:
  - path: /etc/ssh/sshd_config.d/00-kaeso-bench.conf
    permissions: "0644"
    content: |
      HostKey /etc/ssh/ssh_host_ed25519_key
      AllowUsers ${USER}
      AuthenticationMethods publickey
      PasswordAuthentication no
      KbdInteractiveAuthentication no
      PermitRootLogin no
      AllowTcpForwarding no
      AllowAgentForwarding no
      AllowStreamLocalForwarding no
      PermitTunnel no
      X11Forwarding no
  - path: /etc/docker/daemon.json
    permissions: "0644"
    content: |
      {"ip": "127.0.0.1"}
swap:
  filename: /swapfile
  size: 4294967296
package_update: true
packages:
  - build-essential
  - cmake
  - pkg-config
  - git
  - jq
  - docker.io
  - docker-compose-v2
  - rustup
runcmd:
  - [passwd, --lock, root]
  - [usermod, --append, --groups, docker, ${USER}]
`;
}

export function dropletRequest({ run, region, size, image, userData: data }) {
  if (!/^\d{1,20}-\d{1,4}$/.test(run)) throw new Error(`${plain(run, 40)} is not <run id>-<attempt>`);
  for (const [what, slug] of Object.entries({ region, size, image })) if (!SLUG.test(slug)) throw new Error(`${plain(slug, 60)} is not a ${what} slug`);
  return {
    name: `${TAG}-${run}`,
    region,
    size,
    image,
    tags: [TAG, `${TAG}-run-${run}`],
    user_data: data,
    ipv6: false,
    monitoring: false,
    backups: false,
    with_droplet_agent: false,
  };
}

export function offered(sizes, size, region) {
  const found = (sizes?.sizes ?? []).find((s) => s?.slug === size);
  return Boolean(found?.available && Array.isArray(found.regions) && found.regions.includes(region));
}

export function staleDroplets(list, now, hours = LIFETIME_HOURS) {
  return (list?.droplets ?? [])
    .filter((d) => Array.isArray(d?.tags) && d.tags.includes(TAG) && Number.isSafeInteger(d.id))
    .filter((d) => now - Date.parse(d.created_at) > hours * 3600 * 1000)
    .map((d) => d.id);
}

export function publicAddress(droplet) {
  const v4 = droplet?.droplet?.networks?.v4 ?? [];
  const address = v4.find((n) => n?.type === "public")?.ip_address;
  return typeof address === "string" && IPV4.test(address) ? address : null;
}

function readJson(path) {
  const size = statSync(path).size;
  if (size > MAX_FILE_BYTES) throw new Error(`${path} is ${size} bytes, more than a benchmark writes`);
  return JSON.parse(readFileSync(path, "utf8"));
}

function readRuns(dir, plan) {
  const runs = [];
  for (let round = 1; round <= plan.rounds; round++) {
    for (const side of ["version", "baseline"]) {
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
  }
  return runs;
}

function git(...args) {
  return execFileSync("git", args, { encoding: "utf8" }).trim();
}

function gh(...args) {
  return execFileSync("gh", args, { encoding: "utf8", maxBuffer: MAX_FILE_BYTES });
}

function tagOf(version) {
  const commit = git("rev-parse", `refs/tags/v${version}^{commit}`);
  return { commit, subject: git("log", "-1", "--format=%s", commit), parent: git("rev-parse", `${commit}^`) };
}

function verifiedRelease(repo, version) {
  const release = JSON.parse(gh("release", "view", `v${version}`, "--repo", repo, "--json", "tagName,isDraft"));
  const manifest = JSON.parse(gh("release", "download", `v${version}`, "--repo", repo, "--pattern", "release.json", "--output", "-"));
  return checkRelease({ version, release, manifest, tag: tagOf(version) });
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
    case "plan": {
      const version = o.version.replace(/^v/, "");
      if (!VERSION.test(version)) throw new Error(`${plain(version, 40)} is not a version like 1.4.0 or 1.4.0-rc.1`);
      const tags = git("tag", "--list", "v*").split("\n").filter(Boolean);
      const baseline = o.baseline ? o.baseline.replace(/^v/, "") : previousRelease(version, tags);
      if (!baseline) throw new Error(`no release before ${version} to compare it with`);
      if (!VERSION.test(baseline) || compareVersions(baseline, version) >= 0) throw new Error(`${plain(baseline, 40)} is not a release before ${version}`);
      const plan = {
        version,
        versionCommit: verifiedRelease(o.repo, version),
        baseline,
        baselineCommit: verifiedRelease(o.repo, baseline),
        rounds: Number.parseInt(o.rounds, 10),
      };
      if (!(plan.rounds >= 1 && plan.rounds <= 9)) throw new Error("rounds are 1 to 9");
      writeFileSync(o.out, `${JSON.stringify(plan, null, 1)}\n`);
      break;
    }
    case "starter": {
      if (!/^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})(?:\[bot\])?$/.test(o.actor ?? "")) throw new Error(`${plain(o.actor, 60)} is not a GitHub account`);
      const permission = JSON.parse(gh("api", `repos/${o.repo}/collaborators/${encodeURIComponent(o.actor)}/permission`));
      if (!mayCreateDroplet({ repository: o.repo, workflowRef: o["workflow-ref"], attempt: Number(o.attempt), permission })) {
        throw new Error(
          `${o.actor} isn't a repository admin, and only a repository admin starts or re-runs a benchmark with a droplet by hand. Ask one, or start a dry run.`,
        );
      }
      break;
    }
    case "user-data":
      writeFileSync(
        o.out,
        userData({
          address: o.address,
          hostPrivate: readFileSync(o["host-key"], "utf8"),
          hostPublic: readFileSync(`${o["host-key"]}.pub`, "utf8"),
          clientPublic: readFileSync(o["client-key"], "utf8"),
        }),
      );
      break;
    case "droplet":
      writeFileSync(
        o.out,
        JSON.stringify(dropletRequest({ run: o.run, region: o.region, size: o.size, image: o.image, userData: readFileSync(o["user-data"], "utf8") })),
      );
      break;
    case "offered":
      process.exitCode = offered(readJson(o.sizes), o.size, o.region) ? 0 : 1;
      break;
    case "stale":
      for (const id of staleDroplets(readJson(o.list), Date.now())) console.log(id);
      break;
    case "address": {
      const address = publicAddress(readJson(o.droplet));
      if (address) console.log(address);
      break;
    }
    case "report": {
      const plan = readJson(o.plan);
      const benchmark = compare({ plan, machine: readJson(o.machine), runs: readRuns(o.runs, plan) });
      writeFileSync(join(o.out, "benchmark.json"), `${JSON.stringify(benchmark, null, 1)}\n`);
      writeFileSync(join(o.out, "benchmark.md"), markdown(benchmark));
      break;
    }
    case "publish": {
      const benchmark = normalize(readJson(o.in), o.version);
      writeFileSync(join(o.out, "benchmark.json"), `${JSON.stringify(benchmark, null, 1)}\n`);
      writeFileSync(join(o.out, "benchmark.md"), markdown(benchmark));
      break;
    }
    default:
      throw new Error("usage: benchmark.mjs plan|starter|user-data|droplet|offered|stale|address|report|publish --name value …");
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
