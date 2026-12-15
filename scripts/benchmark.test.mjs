import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";
import {
  TAG,
  checkRelease,
  compare,
  compareVersions,
  dropletRequest,
  format,
  judge,
  mayCreateDroplet,
  markdown,
  median,
  normalize,
  offered,
  plain,
  previousRelease,
  publicAddress,
  staleDroplets,
  userData,
  valueAt,
} from "./benchmark.mjs";

const script = join(dirname(fileURLToPath(import.meta.url)), "benchmark.mjs");
const NEW = "a".repeat(40);
const OLD = "b".repeat(40);
const plan = { version: "3.4.6", versionCommit: NEW, baseline: "3.4.5", baselineCommit: OLD, rounds: 3 };

function report({ version, commit, rps, overhead, ttfb = 1, checks = [] }) {
  return {
    kaeso: { version, commit: commit.slice(0, 12), profile: "release" },
    machine: { cpu: "Example CPU @ 2.0GHz", cores: 4, memory_bytes: 8 * 1024 ** 3, os: "Linux", arch: "x86_64" },
    parameters: { stream_sizes: [100, 5000], smoke: false, app_format: "OpenAI Chat Completions" },
    results: {
      baseline: { requests_per_second: rps, overhead_ms: { p50: overhead, p99: overhead * 3 }, gateway_cpu_us_per_request: 120 },
      streams: [
        { streams: 100, added_ttfb_ms: { p50: ttfb, p99: ttfb * 2 }, memory: { per_open_stream_bytes: 30000, peak_bytes: 60 * 1024 ** 2 } },
        { streams: 5000, added_ttfb_ms: { p50: ttfb * 4, p99: ttfb * 8 }, memory: { per_open_stream_bytes: 31000, peak_bytes: 200 * 1024 ** 2 } },
      ],
      masking: { megabytes_per_second: 180 },
      checks: [{ scenario: "baseline", name: "every request completed", passed: true, detail: "" }, ...checks],
    },
  };
}

function runs(newRps, oldRps, extra = {}) {
  const out = [];
  for (let round = 1; round <= 3; round++) {
    out.push({
      side: "version",
      round,
      exit: 0,
      report: report({ version: "3.4.6", commit: NEW, rps: newRps[round - 1], overhead: 0.05 }),
      ...extra[`version-${round}`],
    });
    out.push({
      side: "baseline",
      round,
      exit: 0,
      report: report({ version: "3.4.5", commit: OLD, rps: oldRps[round - 1], overhead: 0.05 }),
      ...extra[`baseline-${round}`],
    });
  }
  return out;
}

const machine = { size: "c-4", region: "lon1", image: "Ubuntu 24.04 (LTS) x64", kernel: "6.8.0-60-generic", docker: "27.5.1", os: "Ubuntu 24.04.3 LTS" };

test("versions sort by semver, pre-releases before their release", () => {
  assert.ok(compareVersions("3.4.5", "3.3.9") > 0);
  assert.ok(compareVersions("3.4.5-rc.2", "3.4.5-rc.10") < 0);
  assert.ok(compareVersions("3.4.5-rc.9", "3.4.5") < 0);
  assert.ok(compareVersions("3.4.5-alpha", "3.4.5-rc.1") < 0);
  assert.equal(compareVersions("1.2.3", "1.2.3"), 0);
  assert.throws(() => compareVersions("1.2", "1.2.3"), /not a version/);
});

test("a release is compared with the release before it, a pre-release with whatever came before it", () => {
  const tags = ["v3.3.0", "v3.4.5-rc.1", "v3.4.5-rc.2", "v3.4.5", "v3.4.6-rc.1", "v3.4.6", "nightly", "v3.5.0"];
  assert.equal(previousRelease("3.4.6", tags), "3.4.5");
  assert.equal(previousRelease("3.4.5", tags), "3.3.0");
  assert.equal(previousRelease("3.4.5-rc.2", tags), "3.4.5-rc.1");
  assert.equal(previousRelease("3.4.6-rc.1", tags), "3.4.5");
  assert.equal(previousRelease("3.3.0", tags), null);
});

test("the built tag must be the one its release names", () => {
  const release = { tagName: "v3.4.6", isDraft: false };
  const tag = { commit: NEW, subject: "Release 3.4.6", parent: OLD };
  assert.equal(checkRelease({ version: "3.4.6", release, manifest: { version: "3.4.6", commit: OLD }, tag }), NEW);
  assert.equal(checkRelease({ version: "3.4.6", release, manifest: { version: "3.4.6", commit: NEW }, tag: { ...tag, subject: "Fix" } }), NEW);
  assert.throws(
    () => checkRelease({ version: "3.4.6", release, manifest: { version: "3.4.6", commit: NEW }, tag }),
    /names a{40}, but the tag v3\.4\.6 is built from b{40}/,
  );
  assert.throws(() => checkRelease({ version: "3.4.6", release: { ...release, isDraft: true }, manifest: { version: "3.4.6", commit: OLD }, tag }), /draft/);
  assert.throws(
    () => checkRelease({ version: "3.4.6", release: { ...release, tagName: "v3.4.5" }, manifest: { version: "3.4.6", commit: OLD }, tag }),
    /tagged v3\.4\.5/,
  );
  assert.throws(() => checkRelease({ version: "3.4.6", release, manifest: { version: "3.4.5", commit: OLD }, tag }), /is for 3\.4\.5/);
});

test("a droplet run goes ahead for Release on prod or a repository admin, never for write access alone", () => {
  const repository = "example/kaeso";
  const byHand = `${repository}/.github/workflows/benchmark.yml@refs/heads/prod`;
  const release = `${repository}/.github/workflows/release.yml@refs/heads/prod`;
  const admin = { permission: "admin", role_name: "admin" };
  const write = { permission: "write", role_name: "write" };
  assert.equal(mayCreateDroplet({ repository, workflowRef: release, attempt: 1, permission: write }), true);
  assert.equal(mayCreateDroplet({ repository, workflowRef: release, attempt: 2, permission: write }), false, "re-running Release's jobs takes an admin");
  assert.equal(mayCreateDroplet({ repository, workflowRef: release, attempt: 2, permission: admin }), true);
  assert.equal(mayCreateDroplet({ repository, workflowRef: byHand, attempt: 1, permission: admin }), true);
  for (const permission of [
    { permission: "write", role_name: "maintain" },
    write,
    { permission: "read", role_name: "read" },
    { permission: "none", role_name: "" },
    {},
  ]) {
    assert.equal(mayCreateDroplet({ repository, workflowRef: byHand, attempt: 1, permission }), false, JSON.stringify(permission));
  }
  assert.equal(mayCreateDroplet({ repository, workflowRef: `${repository}/.github/workflows/release.yml@refs/heads/dev`, attempt: 1, permission: {} }), false);
  assert.equal(mayCreateDroplet({ repository, workflowRef: `other/kaeso/.github/workflows/release.yml@refs/heads/prod`, attempt: 1, permission: {} }), false);
});

test("numbers are found by path, streams by their count", () => {
  const r = report({ version: "3.4.6", commit: NEW, rps: 5000, overhead: 0.05 }).results;
  assert.equal(valueAt(r, ["baseline", "requests_per_second"]), 5000);
  assert.equal(valueAt(r, ["streams", { streams: 5000 }, "added_ttfb_ms", "p99"]), 8);
  assert.equal(valueAt(r, ["streams", { streams: 1000 }, "added_ttfb_ms", "p99"]), null);
  assert.equal(valueAt(r, ["portal", "requests_per_second"]), null);
  assert.equal(valueAt({ baseline: { requests_per_second: "fast" } }, ["baseline", "requests_per_second"]), null);
  assert.equal(median([3, 1, 2]), 2);
  assert.equal(median([4, 1, 2, 3]), 2.5);
  assert.equal(median([]), null);
});

test("a regression is worse past the threshold with the runs apart", () => {
  const lower = { better: "lower" };
  const higher = { better: "higher" };
  assert.equal(judge(higher, [100, 101, 99], [80, 81, 79]).regression, true);
  assert.ok(Math.abs(judge(higher, [100, 101, 99], [80, 81, 79]).change + 0.2) < 1e-9);
  assert.equal(judge(higher, [100, 101, 70], [80, 81, 79]).regression, false, "overlapping runs are noise");
  assert.equal(judge(higher, [100, 101, 99], [95, 96, 94]).regression, false, "5 % is under the threshold");
  assert.equal(judge(higher, [100, 101, 99], [120, 121, 119]).regression, false, "faster is no regression");
  assert.equal(judge(lower, [1, 1.1, 0.9], [1.5, 1.4, 1.6]).regression, true);
  assert.equal(judge(lower, [1, 1.1, 0.9], [0.5, 0.4, 0.6]).regression, false);
  assert.deepEqual(judge(lower, [], [1]), { baseline: null, version: 1, change: null, regression: false });
  assert.equal(judge(lower, [0, 0, 0], [1, 1, 1]).change, null);
});

test("the comparison takes the medians of both releases' runs in their order", () => {
  const b = compare({ plan, machine, runs: runs([5200, 5300, 5100], [5000, 5050, 4950]) });
  assert.deepEqual(b.order, ["version", "baseline", "version", "baseline", "version", "baseline"]);
  const rps = b.metrics.find((m) => m.scenario === "Baseline" && m.name === "Requests/s");
  assert.equal(rps.version, 5200);
  assert.equal(rps.baseline, 5000);
  assert.deepEqual(rps.runs.version, [5200, 5300, 5100]);
  assert.equal(rps.regression, false);
  assert.ok(b.metrics.some((m) => m.scenario === "5,000 streams" && m.name === "Added time to first byte p99" && m.version === 8));
  assert.ok(!b.metrics.some((m) => m.scenario === "MCP portal"), "a scenario neither release ran has no rows");
  assert.deepEqual(b.regressions, []);
  assert.deepEqual(b.commits, { version: NEW, baseline: OLD });
  assert.equal(b.machine.cpu, "Example CPU @ 2.0GHz");
  assert.equal(b.machine.cores, 4);
  assert.equal(b.profile, "release");
  assert.ok(b.runs.every((run) => run.counted && run.problems.length === 0));
  assert.equal(b.complete, true);
});

test("a slower release is named as a regression", () => {
  const b = compare({ plan, machine, runs: runs([4000, 4100, 3900], [5000, 5050, 4950]) });
  assert.deepEqual(b.regressions, ["Baseline: Requests/s"]);
  const md = markdown(b);
  assert.match(md, /\| Baseline \| Requests\/s \| 5,000 \| 4,000 \| −20\.0 % \| regression \|/);
  assert.match(md, /\*\*1 regression past 10 %:\*\* Baseline: Requests\/s\./);
});

test("runs of the wrong build don't count, and failed checks are named", () => {
  const wrong = { report: report({ version: "3.4.6", commit: OLD, rps: 1, overhead: 9 }) };
  const failing = {
    exit: 1,
    report: report({
      version: "3.4.5",
      commit: OLD,
      rps: 5050,
      overhead: 0.05,
      checks: [{ scenario: "slow-clients", name: "every stalled stream ended", passed: false }],
    }),
  };
  const b = compare({
    plan,
    machine,
    runs: runs([5200, 5300, 5100], [5000, 5050, 4950], { "version-2": wrong, "baseline-3": failing, "version-3": { exit: 101, report: null } }),
  });
  const rps = b.metrics.find((m) => m.scenario === "Baseline" && m.name === "Requests/s");
  assert.deepEqual(rps.runs.version, [5200]);
  assert.deepEqual(rps.runs.baseline, [5000, 5050, 5050]);
  assert.deepEqual(
    b.runs.filter((run) => run.problems.length).map((run) => [run.side, run.round, run.counted, run.problems]),
    [
      ["version", 2, false, [`reports 3.4.6 at ${OLD.slice(0, 12)} instead of 3.4.6 at ${NEW.slice(0, 12)}`]],
      ["version", 3, false, ["exited with 101 and wrote no report"]],
      ["baseline", 3, true, ['failed the check "every stalled stream ended" in slow-clients']],
    ],
  );
  assert.equal(b.complete, true);
  const none = compare({
    plan,
    machine,
    runs: runs([1, 1, 1], [1, 1, 1], { "baseline-1": { report: null }, "baseline-2": { report: null }, "baseline-3": { report: null } }),
  });
  assert.equal(none.complete, false, "a release without a counted run leaves nothing to compare");
  const md = markdown(b);
  assert.match(md, /- 3\.4\.6, round 3 \(not counted\): exited with 101 and wrote no report/);
  assert.match(md, /- 3\.4\.5, round 3: failed the check "every stalled stream ended" in slow-clients/);
});

test("text from the machine can't add Markdown, links or HTML", () => {
  assert.equal(plain("Intel | <img src=x> [a](https://example.com) `x`"), "Intel img src x a (https://example.com) x");
  assert.equal(plain(undefined), "unknown");
  assert.equal(plain("x".repeat(500)).length, 120);
  const b = compare({ plan, machine: { ...machine, kernel: "6.8 | **bold** <b>", docker: "::warning::x" }, runs: runs([1, 1, 1], [1, 1, 1]) });
  const md = markdown(b);
  assert.ok(md.includes("kernel 6.8 bold b, Docker ::warning::x"));
  assert.ok(!md.includes("<b>"));
});

test("numbers read the way kaeso-bench writes them", () => {
  assert.equal(format(0.0532, "ms"), "53 µs");
  assert.equal(format(1.234, "ms"), "1.23 ms");
  assert.equal(format(123.4, "ms"), "123 ms");
  assert.equal(format(1500, "us"), "1.50 ms");
  assert.equal(format(31000, "bytes"), "30.3 KiB");
  assert.equal(format(200 * 1024 ** 2, "bytes"), "200.0 MiB");
  assert.equal(format(5123.4, "rate"), "5,123");
  assert.equal(format(12.34, "rate"), "12.3");
  assert.equal(format(null, "ms"), "n/a");
});

test("only what normalize keeps of an artifact is published", () => {
  const b = compare({ plan, machine, runs: runs([4000, 4100, 3900], [5000, 5050, 4950]) });
  const tampered = {
    ...structuredClone(b),
    extra: "<script>",
    machine: { ...b.machine, cpu: "<img src=x onerror=alert(1)>" },
    metrics: b.metrics.map((m, i) => (i === 0 ? { ...m, name: "[x](javascript:alert(1))", unit: "<b>", runs: { baseline: [1, "2"], version: [] } } : m)),
    parameters: { stream_sizes: [100, "x"], "../path": 1, smoke: false },
  };
  const out = normalize(tampered, "3.4.6");
  assert.equal(out.extra, undefined);
  assert.equal(out.machine.cpu, "img src x onerror alert(1)");
  assert.equal(out.metrics[0].name, "x (javascript:alert(1))");
  assert.equal(out.metrics[0].unit, "rate");
  assert.deepEqual(out.metrics[0].runs.baseline, [1]);
  assert.deepEqual(out.parameters, { stream_sizes: [100], smoke: false });
  assert.deepEqual(out.regressions, ["Baseline: x (javascript:alert(1))"]);
  assert.deepEqual(normalize(normalize(b, "3.4.6"), "3.4.6"), normalize(b, "3.4.6"));
  assert.throws(() => normalize(b, "3.4.7"), /is for 3\.4\.6, not 3\.4\.7/);
  assert.throws(() => normalize(b, "../3.4.6"), /not a version/);
  assert.throws(() => normalize({ ...b, commits: { version: "x", baseline: OLD } }, "3.4.6"), /names no commits/);
  assert.throws(() => normalize({ ...b, schema: 2 }, "3.4.6"), /schema 1/);
  assert.throws(() => normalize({ ...b, complete: false }, "3.4.6"), /lacks a counted run/);
});

function keys() {
  const dir = mkdtempSync(join(tmpdir(), "bench-keys-"));
  execFileSync("ssh-keygen", ["-q", "-t", "ed25519", "-N", "", "-C", "", "-f", join(dir, "host")]);
  execFileSync("ssh-keygen", ["-q", "-t", "ed25519", "-N", "", "-C", "runner@example", "-f", join(dir, "client")]);
  return dir;
}

test("the droplet's user data holds public keys, its own host key and a firewall for the runner alone", () => {
  const dir = keys();
  try {
    const hostPrivate = readFileSync(join(dir, "host"), "utf8");
    const hostPublic = readFileSync(join(dir, "host.pub"), "utf8");
    const clientPublic = readFileSync(join(dir, "client.pub"), "utf8");
    const text = userData({ address: "192.0.2.10", hostPrivate, hostPublic, clientPublic });
    assert.ok(text.startsWith("#cloud-config\n"));
    const data = parse(text);
    assert.equal(data.ssh_keys.ed25519_private, hostPrivate.trim() + "\n");
    assert.equal(data.ssh_keys.ed25519_public, hostPublic.trim());
    assert.deepEqual(data.ssh_genkeytypes, []);
    assert.equal(data.ssh_deletekeys, true);
    assert.equal(data.ssh_pwauth, false);
    assert.equal(data.disable_root, true);
    assert.deepEqual(data.users, [
      { name: "bench", shell: "/bin/bash", lock_passwd: true, ssh_authorized_keys: [clientPublic.trim().split(" ").slice(0, 2).join(" ")] },
    ]);
    assert.deepEqual(data.bootcmd, [
      ["systemd-run", "--unit=kaeso-bench-power-off", "--on-active=3h", "/usr/bin/systemctl", "poweroff"],
      ["ufw", "default", "deny", "incoming"],
      ["ufw", "default", "allow", "outgoing"],
      ["ufw", "allow", "proto", "tcp", "from", "192.0.2.10", "to", "any", "port", "22"],
      ["ufw", "--force", "enable"],
    ]);
    const sshd = data.write_files.find((f) => f.path === "/etc/ssh/sshd_config.d/00-kaeso-bench.conf").content;
    for (const line of ["AllowUsers bench", "AuthenticationMethods publickey", "PasswordAuthentication no", "PermitRootLogin no", "AllowTcpForwarding no"]) {
      assert.ok(sshd.split("\n").includes(line), line);
    }
    assert.equal(data.write_files.find((f) => f.path === "/etc/docker/daemon.json").content.trim(), '{"ip": "127.0.0.1"}');
    assert.ok(!text.includes("runner@example"), "key comments stay on the runner");
    assert.equal(text.match(/PRIVATE KEY-----/g).length, 2, "the host key is the only private key");
    assert.throws(() => userData({ address: "192.0.2.10/0", hostPrivate, hostPublic, clientPublic }), /not an IPv4 address/);
    assert.throws(() => userData({ address: "0.0.0.0\n  - [rm]", hostPrivate, hostPublic, clientPublic }), /not an IPv4 address/);
    assert.throws(() => userData({ address: "192.0.2.10", hostPrivate, hostPublic, clientPublic: "ssh-rsa AAAA" }), /ssh-ed25519/);
    assert.throws(() => userData({ address: "192.0.2.10", hostPrivate: "key\nruncmd: [x]", hostPublic, clientPublic }), /private key/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("the droplet request names the run, adds no DigitalOcean key or agent, and checks its slugs", () => {
  const body = dropletRequest({ run: "123456-2", region: "lon1", size: "c-4", image: "ubuntu-24-04-x64", userData: "#cloud-config\n" });
  assert.deepEqual(body, {
    name: "kaeso-bench-123456-2",
    region: "lon1",
    size: "c-4",
    image: "ubuntu-24-04-x64",
    tags: [TAG, "kaeso-bench-run-123456-2"],
    user_data: "#cloud-config\n",
    ipv6: false,
    monitoring: false,
    backups: false,
    with_droplet_agent: false,
  });
  assert.throws(() => dropletRequest({ run: "1-1;x", region: "lon1", size: "c-4", image: "u", userData: "" }), /run id/);
  assert.throws(() => dropletRequest({ run: "1-1", region: "LON 1", size: "c-4", image: "u", userData: "" }), /region slug/);
});

test("sizes, stale droplets and addresses are read from DigitalOcean's answers", () => {
  const sizes = {
    sizes: [
      { slug: "c-4", available: true, regions: ["lon1", "nyc1"] },
      { slug: "c-8", available: false, regions: ["lon1"] },
    ],
  };
  assert.equal(offered(sizes, "c-4", "lon1"), true);
  assert.equal(offered(sizes, "c-4", "ams3"), false);
  assert.equal(offered(sizes, "c-8", "lon1"), false);
  assert.equal(offered({}, "c-4", "lon1"), false);
  const now = Date.parse("2026-12-15T12:00:00Z");
  const list = {
    droplets: [
      { id: 1, tags: [TAG], created_at: "2026-12-15T08:59:00Z" },
      { id: 2, tags: [TAG], created_at: "2026-12-15T09:30:00Z" },
      { id: 3, tags: ["web"], created_at: "2026-12-01T00:00:00Z" },
      { id: "4; rm", tags: [TAG], created_at: "2026-12-01T00:00:00Z" },
    ],
  };
  assert.deepEqual(staleDroplets(list, now), [1]);
  assert.equal(
    publicAddress({
      droplet: {
        networks: {
          v4: [
            { type: "private", ip_address: "10.0.0.2" },
            { type: "public", ip_address: "192.0.2.7" },
          ],
        },
      },
    }),
    "192.0.2.7",
  );
  assert.equal(publicAddress({ droplet: { networks: { v4: [{ type: "public", ip_address: "192.0.2.7 -oProxyCommand=x" }] } } }), null);
  assert.equal(publicAddress({ droplet: { networks: { v4: [] } } }), null);
});

test("report and publish write benchmark.json and benchmark.md from the run's files", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-report-"));
  try {
    writeFileSync(join(dir, "plan.json"), JSON.stringify(plan));
    writeFileSync(join(dir, "machine.json"), JSON.stringify(machine));
    for (const run of runs([5200, 5300, 5100], [5000, 5050, 4950])) {
      const at = join(dir, "runs", `${run.side}-${run.round}`);
      mkdirSync(at, { recursive: true });
      writeFileSync(join(at, "report.json"), JSON.stringify(run.report));
      writeFileSync(join(at, "exit"), "0\n");
    }
    execFileSync("node", [
      script,
      "report",
      "--plan",
      join(dir, "plan.json"),
      "--machine",
      join(dir, "machine.json"),
      "--runs",
      join(dir, "runs"),
      "--out",
      dir,
    ]);
    const written = JSON.parse(readFileSync(join(dir, "benchmark.json"), "utf8"));
    assert.equal(written.version, "3.4.6");
    assert.equal(written.runs.length, 6);
    assert.match(readFileSync(join(dir, "benchmark.md"), "utf8"), /^## Kaeso 3\.4\.6 against 3\.4\.5\n/);
    mkdirSync(join(dir, "publish"));
    execFileSync("node", [script, "publish", "--in", join(dir, "benchmark.json"), "--version", "3.4.6", "--out", join(dir, "publish")]);
    assert.equal(readFileSync(join(dir, "publish", "benchmark.md"), "utf8"), readFileSync(join(dir, "benchmark.md"), "utf8"));
    const refused = (() => {
      try {
        execFileSync("node", [script, "publish", "--in", join(dir, "benchmark.json"), "--version", "3.4.7", "--out", join(dir, "publish")], { stdio: "pipe" });
        return "";
      } catch (error) {
        return String(error.stderr);
      }
    })();
    assert.match(refused, /::error::benchmark\.json is for 3\.4\.6, not 3\.4\.7/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
