import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import {
  checkRelease,
  compare,
  compareVersions,
  format,
  judge,
  markdown,
  median,
  plain,
  previousRelease,
  runOrder,
  sideOrder,
  toolchainChannel,
  valueAt,
} from "./benchmark.mjs";

const script = join(dirname(fileURLToPath(import.meta.url)), "benchmark.mjs");
const build = join(dirname(fileURLToPath(import.meta.url)), "benchmark", "build.sh");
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

test("the toolchain is the channel rust-toolchain.toml pins", () => {
  const file = '[toolchain]\nchannel = "1.100.1"\ncomponents = ["rustfmt", "clippy", "llvm-tools"]\nprofile = "minimal"\n';
  assert.equal(toolchainChannel(file), "1.100.1");
  assert.equal(toolchainChannel('# pinned\n[toolchain] # the one CI uses\n  channel   =   "1.99.0" # comment\n'), "1.99.0");
  assert.equal(toolchainChannel('[other]\nchannel = "nightly"\n[toolchain]\nchannel = "stable"\n'), "stable");
  assert.throws(() => toolchainChannel('[other]\nchannel = "1.100.1"\n'), /pins no channel/);
  assert.throws(() => toolchainChannel('[toolchain]\nchannel = "1.100.1 --default"\n'), /no toolchain name/);
  assert.throws(() => toolchainChannel('[toolchain]\nchannel = "-v"\n'), /no toolchain name/);
});

// rustup 1.26, as Ubuntu 24.04 ships it in /usr/bin, with two toolchains and none of them the default: a
// toolchain install needs a name, and after installing it fails looking for itself in ~/.cargo to update
// unless told not to; `rustup show` lists the toolchains and fails.
const RUSTUP_126 = `#!/usr/bin/env bash
echo "rustup $*" >> "$LOG"
case "$*" in
  "toolchain install") echo "error: The following required arguments were not provided: <toolchain>... For more information try --help" >&2; exit 1 ;;
  show) printf 'installed toolchains\n--------------------\n\n1.100.0-x86_64-unknown-linux-gnu\n1.100.1-x86_64-unknown-linux-gnu\n'; echo "error: no default toolchain configured" >&2; exit 1 ;;
  "toolchain install "*--no-self-update*) exit 0 ;;
  "toolchain install "*) echo "info: default toolchain set to '1.100.1-x86_64-unknown-linux-gnu'"; echo "error: rustup is not installed at '/root/.cargo'" >&2; exit 1 ;;
  *) echo "error: unexpected rustup $*" >&2; exit 1 ;;
esac
`;

// Stricter than any rustup: cargo runs only with a toolchain on its command line, so the build never relies on the toolchain file.
const CARGO = `#!/usr/bin/env bash
[[ "$1" == +* ]] || { echo "error: no default toolchain configured" >&2; exit 1; }
if [[ "$2" == metadata ]]; then printf '{"target_directory":"%s"}\\n' "$CARGO_TARGET_DIR"; exit 0; fi
echo "cargo $*" >> "$LOG"
profile=debug
for arg in "$@"; do [[ "$arg" == --release ]] && profile=release; done
mkdir -p "$CARGO_TARGET_DIR/$profile" && echo "kaeso-bench of $(pwd)" > "$CARGO_TARGET_DIR/$profile/kaeso-bench"
`;

test("build.sh installs the tag's toolchain by name and builds with it, without a default toolchain", () => {
  const dir = mkdtempSync(join(tmpdir(), "bench-build-"));
  try {
    const bin = join(dir, "bin");
    const src = join(dir, "src");
    mkdirSync(bin);
    mkdirSync(src);
    for (const [name, text] of [
      ["rustup", RUSTUP_126],
      ["cargo", CARGO],
    ]) {
      writeFileSync(join(bin, name), text);
      chmodSync(join(bin, name), 0o755);
    }
    writeFileSync(join(src, "rust-toolchain.toml"), '[toolchain]\nchannel = "1.100.1"\ncomponents = ["rustfmt"]\nprofile = "minimal"\n');
    const log = join(dir, "log");
    const env = { ...process.env, PATH: `${bin}:${process.env.PATH}`, LOG: log, CARGO_TARGET_DIR: join(dir, "target") };
    for (const [profile, flags] of [
      ["release", " --release"],
      ["debug", ""],
    ]) {
      writeFileSync(log, "");
      const to = join(dir, `kaeso-bench-${profile}`);
      execFileSync("bash", [build, src, profile, to], { env, stdio: "pipe" });
      assert.equal(readFileSync(to, "utf8"), `kaeso-bench of ${src}\n`);
      assert.deepEqual(readFileSync(log, "utf8").trim().split("\n"), [
        "rustup toolchain install 1.100.1 --profile minimal --no-self-update",
        `cargo +1.100.1 build --locked${flags} -p kaeso-bench`,
      ]);
    }
    assert.throws(() => execFileSync("bash", [build, src, "fast", join(dir, "out")], { env, stdio: "pipe" }), /usage: build\.sh/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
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
