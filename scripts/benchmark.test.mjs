import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import {
  checkRelease,
  compare,
  compareVersions,
  format,
  gatewayImage,
  judge,
  markdown,
  median,
  plain,
  previousRelease,
  runOrder,
  sideOrder,
  valueAt,
} from "./benchmark.mjs";

const script = join(dirname(fileURLToPath(import.meta.url)), "benchmark.mjs");
const runScript = join(dirname(fileURLToPath(import.meta.url)), "benchmark", "run.sh");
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
        { streams: 100, new_stream_added_ttfb_ms: { p50: ttfb }, memory: { per_open_stream_bytes: 30000, peak_bytes: 60 * 1024 ** 2 } },
        { streams: 5000, new_stream_added_ttfb_ms: { p50: ttfb * 4 }, memory: { per_open_stream_bytes: 31000, peak_bytes: 200 * 1024 ** 2 } },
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

test("numbers are found by path, streams by their count", () => {
  const r = report({ version: "3.4.6", commit: NEW, rps: 5000, overhead: 0.05 }).results;
  assert.equal(valueAt(r, ["baseline", "requests_per_second"]), 5000);
  assert.equal(valueAt(r, ["streams", { streams: 5000 }, "new_stream_added_ttfb_ms", "p50"]), 4);
  assert.equal(valueAt(r, ["streams", { streams: 1000 }, "new_stream_added_ttfb_ms", "p50"]), null);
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
  // Real runs of a figure that moves by a quarter between two runs of one release, marked before the ranges counted.
  const noise = judge(lower, [5.093, 5.824, 5.724], [6.887, 7.261, 8.46]);
  assert.equal(noise.regression, false, "the medians lie closer together than one release's own runs");
  assert.ok(noise.change > 0.26);
  assert.equal(judge(lower, [5.093, 5.824, 5.724], [7.587, 7.961, 9.16]).regression, true, "further apart than that, it is one");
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
  assert.ok(b.metrics.some((m) => m.scenario === "5,000 streams" && m.name === "Added time to first byte p50, all open" && m.version === 4));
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
  assert.match(md, /\| Baseline \| Requests\/s \| 5,000 \(4,950 to 5,050\) \| 4,000 \(3,900 to 4,100\) \| −20\.0 % \| regression \|/);
  assert.match(md, /\*\*1 regression past 10 %:\*\* Baseline: Requests\/s\./);
});

// Rounds of [first byte in ms, share of the machine busy, the gateway's µs per stream] of new streams beside `streams` open ones.
function streaming(streams, baseline, version) {
  const side = (name, rounds) =>
    rounds.map(([p50, machine_busy, gateway_cpu_us_per_stream], i) => {
      const r = report({ version: name === "version" ? "3.4.6" : "3.4.5", commit: name === "version" ? NEW : OLD, rps: 5000, overhead: 0.05 });
      r.parameters.stream_sizes = [streams];
      r.results.streams = [{ streams, new_stream_added_ttfb_ms: { p50 }, machine_busy, gateway_cpu_us_per_stream }];
      return { side: name, round: i + 1, exit: 0, report: r };
    });
  return compare({ plan, machine, runs: [...side("baseline", baseline), ...side("version", version)] });
}
const firstByte = (b) => b.metrics.find((m) => m.name === "Added time to first byte p50, all open");
const slower = (rounds, factor, column) => rounds.map((run) => run.map((v, i) => (i === column ? v * factor : v)));

// Measured rounds of one release at 2,500 streams, where the machine has room.
const ROOM = [
  [0.92, 0.617, 5502],
  [1.001, 0.6, 5497],
  [0.922, 0.587, 5432],
];
// Measured first bytes of two releases that turned out equal in 22 further rounds, on a machine both fill.
const FULL = [
  [44.7, 0.991, 5301],
  [57.0, 0.993, 5320],
  [52.5, 0.992, 5310],
];
const FULL_NEXT = [
  [88.9, 0.99, 5310],
  [57.8, 0.994, 5329],
  [87.8, 0.992, 5301],
];

test("the first byte on a machine both releases fill isn't judged, and the report says so with the load beside it", () => {
  const b = streaming(5000, FULL, FULL_NEXT);
  assert.equal(firstByte(b).machine_full, true);
  assert.deepEqual(b.regressions, []);
  const md = markdown(b);
  assert.match(
    md,
    /\| 5,000 streams \| Added time to first byte p50, all open \| 52\.5 ms \(44\.7 ms to 57\.0 ms\) \| 87\.8 ms \(57\.8 ms to 88\.9 ms\) \| \+67\.2 % \| machine full, not judged \|/,
  );
  assert.match(md, /\| 5,000 streams \| Machine busy, all open \| 99\.2 % \(99\.1 % to 99\.3 %\) \| 99\.2 % \(99\.0 % to 99\.4 %\) \| ±0\.0 % \| {2}\|/);
  assert.match(md, /isn't judged where the machine was at least 95 % busy with both releases/);
  assert.match(md, /^Not judged, because both releases filled the machine: 5,000 streams: Added time to first byte p50, all open \(\+67\.2 %\)\.$/m);
});

test("without a measured load of at least 95 % for both releases, the first byte is judged", () => {
  const load = (rounds, busy) => rounds.map(([ms, , us]) => [ms, busy, us]);
  assert.equal(firstByte(streaming(5000, load(FULL, 0.95), load(FULL_NEXT, 0.95))).machine_full, true);
  for (const [why, baseline, version] of [
    ["nobody measured the load", load(FULL), load(FULL_NEXT)],
    ["the load of the release before is missing", load(FULL), FULL_NEXT],
    ["the release before had room", load(FULL, 0.949), FULL_NEXT],
    ["the new release had room", FULL, load(FULL_NEXT, 0.949)],
  ]) {
    const row = firstByte(streaming(5000, baseline, version));
    assert.equal("machine_full" in row, false, why);
    assert.equal(row.regression, true, why);
  }
  const unmeasured = markdown(streaming(5000, load(FULL), load(FULL_NEXT)));
  assert.ok(!/busy|judged/.test(unmeasured), "a report without the load doesn't speak of it");
});

test("a release that answers 20 % slower while the machine has room is a regression", () => {
  assert.deepEqual(streaming(2500, ROOM, ROOM).regressions, []);
  assert.deepEqual(streaming(2500, ROOM, slower(ROOM, 1.2, 0)).regressions, ["2,500 streams: Added time to first byte p50, all open"]);
});

test("a release that alone fills the machine is a regression by its first byte, the load and its processor time", () => {
  const before = [
    [1.222, 0.767, 5310],
    [1.599, 0.799, 5340],
    [1.193, 0.759, 5280],
  ];
  const after = [
    [18.8, 0.994, 7700],
    [13.3, 0.991, 7740],
    [17.1, 0.993, 7650],
  ];
  const b = streaming(5000, before, after);
  assert.deepEqual(b.regressions, [
    "5,000 streams: Added time to first byte p50, all open",
    "5,000 streams: Machine busy, all open",
    "5,000 streams: Gateway CPU per stream",
  ]);
  assert.ok(!markdown(b).includes("not judged"));
});

test("a release that needs more processor time on a machine both fill is a regression by that time", () => {
  const b = streaming(5000, FULL, slower(FULL_NEXT, 1.2, 2));
  assert.equal(firstByte(b).machine_full, true);
  assert.deepEqual(b.regressions, ["5,000 streams: Gateway CPU per stream"]);
  assert.match(
    markdown(b),
    /\| 5,000 streams \| Gateway CPU per stream \| 5\.31 ms \(5\.30 ms to 5\.32 ms\) \| 6\.37 ms \(6\.36 ms to 6\.39 ms\) \| \+20\.0 % \| regression \|/,
  );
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
  assert.equal(format(0.9917, "share"), "99.2 %");
  assert.equal(format(null, "ms"), "n/a");
});

function cli(...args) {
  try {
    return { out: execFileSync("node", [script, ...args], { encoding: "utf8", stdio: "pipe" }), err: "", code: 0 };
  } catch (error) {
    return { out: String(error.stdout), err: String(error.stderr), code: error.status };
  }
}

test("report writes benchmark.json and benchmark.md from the run's files, and fails without both releases", () => {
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
    const args = ["report", "--plan", join(dir, "plan.json"), "--machine", join(dir, "machine.json"), "--runs", join(dir, "runs"), "--out", dir];
    assert.equal(cli(...args).code, 0);
    const written = JSON.parse(readFileSync(join(dir, "benchmark.json"), "utf8"));
    assert.equal(written.version, "3.4.6");
    assert.equal(written.complete, true);
    assert.equal(written.runs.length, 6);
    assert.match(readFileSync(join(dir, "benchmark.md"), "utf8"), /^## Kaeso 3\.4\.6 against 3\.4\.5\n/);
    for (let round = 1; round <= 3; round++) rmSync(join(dir, "runs", `baseline-${round}`, "report.json"));
    const failed = cli(...args);
    assert.equal(failed.code, 1);
    assert.match(failed.err, /::error::a release has no run that counts/);
    assert.equal(JSON.parse(readFileSync(join(dir, "benchmark.json"), "utf8")).complete, false, "the report is still written for whoever reads the run");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("previous picks the baseline from git ls-remote's tags", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-tags-"));
  try {
    const sha = "c".repeat(40);
    const lines = ["v3.4.5", "v3.4.5^{}", "v3.4.6-rc.1", "v3.4.6", "v3.5.0", "nightly"].map((t) => `${sha}\trefs/tags/${t}`);
    writeFileSync(join(dir, "tags"), `${lines.join("\n")}\n`);
    assert.equal(cli("previous", "--version", "3.4.6", "--tags", join(dir, "tags")).out.trim(), "3.4.5");
    assert.equal(cli("previous", "--version", "3.4.6-rc.2", "--tags", join(dir, "tags")).out.trim(), "3.4.6-rc.1");
    assert.match(cli("previous", "--version", "3.4.5", "--tags", join(dir, "tags")).err, /no release before 3\.4\.5/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("source names the commit a clone of the tag is built from, after checking it against release.json", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-source-"));
  try {
    const git = (...args) =>
      execFileSync("git", ["-C", dir, "-c", "user.name=Example", "-c", "user.email=owner@example.com", "-c", "commit.gpgsign=false", ...args], {
        encoding: "utf8",
      }).trim();
    git("init", "-q");
    git("commit", "-q", "--allow-empty", "-m", "Fix");
    const source = git("rev-parse", "HEAD");
    git("commit", "-q", "--allow-empty", "-m", "Release 3.4.6");
    const tagged = git("rev-parse", "HEAD");
    const manifest = join(dir, "release.json");
    writeFileSync(manifest, JSON.stringify({ version: "3.4.6", commit: source }));
    assert.equal(cli("source", "--version", "3.4.6", "--dir", dir, "--manifest", manifest).out.trim(), tagged);
    writeFileSync(manifest, JSON.stringify({ version: "3.4.6", commit: tagged }));
    assert.match(cli("source", "--version", "3.4.6", "--dir", dir, "--manifest", manifest).err, /names \w+, but the tag v3\.4\.6 is built from/);
    assert.match(cli("source", "--version", "3.4.6;x", "--dir", dir, "--manifest", manifest).err, /not a version/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

const digest = (c) => `sha256:${c.repeat(64)}`;
const manifest = (version, commit, c) => ({ version, commit, images: { gateway: { name: "ghcr.io/logicplanes/kaeso-gateway", digest: digest(c) } } });

test("the measured image is the one release.json names by its digest", () => {
  assert.equal(gatewayImage(manifest("3.4.6", NEW, "a")), `ghcr.io/logicplanes/kaeso-gateway@${digest("a")}`);
  for (const gateway of [
    undefined,
    { name: "ghcr.io/example/kaeso-gateway", digest: digest("a") },
    { name: "ghcr.io/logicplanes/kaeso-gateway", digest: "latest" },
  ]) {
    assert.throws(() => gatewayImage({ version: "3.4.6", images: { gateway } }), /release\.json of 3\.4\.6 names no gateway image/);
  }
});

test("a report of published images names them and the load, and an older plan's report doesn't change", () => {
  const all = runs([5200, 5300, 5100], [5000, 5050, 4950]);
  const before = compare({ plan, machine, runs: all });
  assert.equal("images" in before || "driver" in before, false);
  assert.match(markdown(before), /^Both releases ran on one droplet/m);
  const images = { version: gatewayImage(manifest("3.4.6", NEW, "a")), baseline: gatewayImage(manifest("3.4.5", OLD, "b")) };
  const now = compare({ plan: { ...plan, images, driver: "c".repeat(40) }, machine, runs: all });
  const { images: named, driver, ...rest } = now;
  assert.deepEqual(rest, before);
  assert.deepEqual([named, driver], [images, "c".repeat(40)]);
  const text = markdown(now);
  assert.match(text, /^The published gateway images of both releases ran on one droplet/m);
  assert.ok(text.includes(`| Images | 3.4.6 \`${images.version}\`, 3.4.5 \`${images.baseline}\` |`));
  assert.ok(text.includes("| Load | one `kaeso-bench` for both, at `cccccccccccc` |"));
});

// Stands in for Docker: an image's program is a file naming the image, and `run` reports the version that image has.
const DOCKER = `#!/usr/bin/env bash
echo "docker $*" >> "$STUBS/log"
case "$1 $2" in
  "image inspect") echo /usr/local/bin/kaeso-instance ;;
  "create "*) echo "$2" ;;
  "cp "*) echo "\${2%:/*}" > "$3" ;;
  "version "*) echo 27.5.1 ;;
  "run "*)
    out="" gateway=""
    for arg in "$@"; do
      case "$arg" in *:/out) out="\${arg%:/out}" ;; *:/gateway:ro) gateway="\${arg%:/gateway:ro}" ;; esac
    done
    if grep -q sha256:aaaa "$gateway/kaeso-instance"; then v=3.4.6; else v=3.4.5; fi
    if [[ "$v" == "$BROKEN" ]]; then echo "kaeso-bench: starting"; echo "thread panicked: no route"; echo "refused KAESO_X" > "$out/gateway.log"; exit 101; fi
    echo "measured $v $*" >> "$STUBS/log"
    jq --arg v "$v" '.[$v]' "$STUBS/reports.json" > "$out/report.json" ;;
esac
`;
const GIT = `#!/usr/bin/env bash
if [[ "$1" == clone ]]; then cp -R "$STUBS/\${6#v}" "\${@: -1}"; else exec "$GIT" "$@"; fi
`;
const CURL = `#!/usr/bin/env bash
[[ "\${@: -1}" =~ /v([0-9.]+)/release.json$ ]] && cp "$STUBS/\${BASH_REMATCH[1]}.json" "$5"
`;

function measured(broken = "", checks = []) {
  const dir = mkdtempSync(join(tmpdir(), "bench-run-"));
  try {
    const realGit = execFileSync("bash", ["-c", "command -v git"], { encoding: "utf8" }).trim();
    const git = (repo, ...args) =>
      execFileSync(realGit, ["-C", repo, "-c", "user.name=t", "-c", "user.email=t@example.com", ...args], { encoding: "utf8" }).trim();
    const reports = {};
    for (const [version, c] of [
      ["3.4.6", "a"],
      ["3.4.5", "b"],
    ]) {
      const repo = join(dir, version);
      mkdirSync(repo);
      git(repo, "init", "--quiet");
      git(repo, "commit", "--quiet", "--allow-empty", "-m", "Work");
      const source = git(repo, "rev-parse", "HEAD");
      git(repo, "commit", "--quiet", "--allow-empty", "-m", `Release ${version}`);
      writeFileSync(join(dir, `${version}.json`), JSON.stringify(manifest(version, source, c)));
      reports[version] = report({ version, commit: git(repo, "rev-parse", "HEAD"), rps: 5000, overhead: 0.05, checks: version === "3.4.5" ? checks : [] });
    }
    writeFileSync(join(dir, "reports.json"), JSON.stringify(reports));
    const bin = join(dir, "bin");
    mkdirSync(bin);
    for (const [name, text] of [
      ["docker", DOCKER],
      ["git", GIT],
      ["curl", CURL],
      ["lscpu", "#!/bin/sh\necho 'Model name: Example CPU'\n"],
    ]) {
      writeFileSync(join(bin, name), text);
      chmodSync(join(bin, name), 0o755);
    }
    const out = join(dir, "out");
    const run = spawnSync("bash", [runScript, "--version", "3.4.6", "--baseline", "3.4.5", "--out", out, "--work", join(dir, "work"), "--rounds", "2"], {
      encoding: "utf8",
      env: { ...process.env, PATH: `${bin}:${process.env.PATH}`, STUBS: dir, GIT: realGit, BROKEN: broken },
    });
    const written = join(out, "benchmark.json");
    return {
      code: run.status,
      said: run.stdout + run.stderr,
      log: readFileSync(join(dir, "log"), "utf8").trim().split("\n"),
      benchmark: existsSync(written) ? JSON.parse(readFileSync(written, "utf8")) : null,
    };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const linux = { skip: process.platform !== "linux" };

test("run.sh measures the published image of each release with one build of the load", linux, () => {
  const { code, said, log, benchmark } = measured();
  assert.equal(code, 0, said);
  const image = (c) => `ghcr.io/logicplanes/kaeso-gateway@${digest(c)}`;
  assert.deepEqual(
    log.filter((line) => line.startsWith("docker pull")),
    [`docker pull --quiet ${image("b")}`, `docker pull --quiet ${image("a")}`],
  );
  assert.equal(log.filter((line) => line.startsWith("docker build ")).length, 1);
  const took = log.filter((line) => line.startsWith("measured "));
  assert.deepEqual(
    took.map((line) => `${line.split(" ")[1]}${line.endsWith("--smoke") ? " tried" : ""}`),
    ["3.4.5 tried", "3.4.6 tried", "3.4.6", "3.4.5", "3.4.5", "3.4.6"],
  );
  assert.equal(new Set(took.map((line) => /kaeso-bench:\S+/.exec(line)[0])).size, 1);
  assert.equal(benchmark.complete, true);
  assert.deepEqual(benchmark.images, { version: image("a"), baseline: image("b") });
  assert.ok(benchmark.runs.every((run) => run.counted));
});

test("run.sh stops before the first round when a release can't be measured, and says why", linux, () => {
  const { code, said, log, benchmark } = measured("3.4.5");
  assert.equal(code, 1);
  assert.match(said, /refused KAESO_X[^]*thread panicked: no route\nrun\.sh: 3\.4\.5 can't be measured/);
  assert.equal(log.filter((line) => line.startsWith("docker run ")).length, 1);
  assert.equal(benchmark, null);
  const failing = measured("", [{ scenario: "portal", name: "every tool call reached the MCP server", passed: false, detail: "90 of 90 failed" }]);
  assert.equal(failing.code, 1);
  assert.match(failing.said, /3\.4\.5 can't be measured/);
  assert.equal(failing.benchmark, null);
});

test("each round starts with the release the round before ended with", () => {
  assert.deepEqual(sideOrder(1), ["version", "baseline"]);
  assert.deepEqual(sideOrder(3), ["version", "baseline", "baseline", "version", "version", "baseline"]);
  assert.equal(cli("order", "--rounds", "2").out.trim(), '["version","baseline","baseline","version"]');
  assert.match(cli("order", "--rounds", "0").err, /not a number of rounds/);
  assert.match(cli("order", "--rounds", "x").err, /not a number of rounds/);
});

test("the runs are read in the order run.sh ran them, A B without an order in the plan", () => {
  assert.deepEqual(runOrder({ rounds: 3, order: ["version", "baseline", "baseline", "version", "version", "baseline"] }), [
    "version",
    "baseline",
    "baseline",
    "version",
    "version",
    "baseline",
  ]);
  assert.deepEqual(runOrder({ rounds: 2 }), ["version", "baseline", "version", "baseline"]);
  assert.deepEqual(runOrder({ rounds: 2, order: ["version", "version", "baseline", "baseline", "baseline"] }), ["version", "baseline", "version", "baseline"]);
  assert.deepEqual(runOrder({ rounds: 1, order: ["version", "version"] }), ["version", "baseline"]);
  assert.deepEqual(runOrder({ rounds: 2, order: ["version", "version", "baseline", "baseline"] }), ["version", "baseline", "version", "baseline"]);
  const dir = mkdtempSync(join(tmpdir(), "bench-order-"));
  try {
    const order = ["version", "baseline", "baseline", "version", "version", "baseline"];
    writeFileSync(join(dir, "plan.json"), JSON.stringify({ ...plan, order }));
    writeFileSync(join(dir, "machine.json"), JSON.stringify(machine));
    for (const run of runs([5200, 5300, 5100], [5000, 5050, 4950])) {
      const at = join(dir, "runs", `${run.side}-${run.round}`);
      mkdirSync(at, { recursive: true });
      writeFileSync(join(at, "report.json"), JSON.stringify(run.report));
      writeFileSync(join(at, "exit"), "0\n");
    }
    assert.equal(cli("report", "--plan", join(dir, "plan.json"), "--machine", join(dir, "machine.json"), "--runs", join(dir, "runs"), "--out", dir).code, 0);
    const written = JSON.parse(readFileSync(join(dir, "benchmark.json"), "utf8"));
    assert.deepEqual(written.order, order);
    assert.deepEqual(
      written.runs.map((r) => `${r.side}-${r.round}`),
      ["version-1", "baseline-1", "baseline-2", "version-2", "version-3", "baseline-3"],
    );
    assert.match(readFileSync(join(dir, "benchmark.md"), "utf8"), /3 times each in turn \(3\.4\.6, 3\.4\.5, 3\.4\.5, 3\.4\.6, 3\.4\.6, 3\.4\.5\)/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
