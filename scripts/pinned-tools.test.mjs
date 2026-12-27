import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { parse } from "yaml";
import { COOLDOWN_DAYS, cratesReleases, githubReleases, HELD, look, newest, pinned, pinsOfTheRepository, renewed, report } from "./pinned-tools.mjs";

const NOW = Date.parse("2026-12-24T06:00:00Z");
const daysAgo = (days) => new Date(NOW - days * 24 * 60 * 60 * 1000).toISOString();
const release = (tag, days) => ({ tag, published: daysAgo(days) });
const said = (file, text) => pinned(file, text).map(({ tool, version, line }) => `${line} ${tool} ${version}`);

test("a version is read from every way a tool is pinned, at the line that says it", () => {
  const cases = [
    ["ci.yml", 'a: 1\nrun: curl -o x "https://github.com/opentofu/opentofu/releases/download/v40.13.9/tofu.zip"\n', "2 opentofu/opentofu 40.13.9"],
    ["a.Dockerfile", "RUN curl https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-40.9.154/${file}\n", "1 nextest-rs/nextest 40.9.154"],
    ["a.Dockerfile", "ADD https://raw.githubusercontent.com/docker/compose/v40.6.1/LICENSE /x", "1 docker/compose 40.6.1"],
    ["ci.yml", "x https://get.helm.sh/helm-v40.3.2-linux-amd64.tar.gz", "1 helm/helm 40.3.2"],
    ["ci.yml", "x https://dl.k8s.io/release/v40.37.2/bin/linux/amd64/kubectl", "1 kubernetes/kubernetes 40.37.2"],
    ["a.Dockerfile", "RUN cargo install cargo-chef --version 40.1.78 --locked \\\n", "1 crate cargo-chef 40.1.78"],
    ["a.Dockerfile", "RUN true \\\n  && cargo install --locked cargo-fuzz \\\n    --version 40.13.2 \\\n  && true", "2 crate cargo-fuzz 40.13.2"],
    ["ci.yml", "run: cargo install cargo-hack@40.6.4 --locked", "1 crate cargo-hack 40.6.4"],
    [".github/workflows/ci.yml", "with:\n  tool: cargo-nextest,osv-scanner@40.7.1\n", "2 google/osv-scanner 40.7.1"],
    [".github/workflows/ci.yml", "  tool: cargo-hack@40.6.4\n", "1 crate cargo-hack 40.6.4"],
    [
      "apps/desktop/project.yml",
      "packages:\n  Sparkle:\n    url: https://github.com/sparkle-project/Sparkle\n    # Why.\n    exactVersion: 40.10.1\n",
      "5 sparkle-project/Sparkle 40.10.1",
    ],
    [".node-version", "40.24.0\n", "1 nodejs/node 40.24.0"],
    ["package.json", '{\n  "packageManager": "pnpm@40.21.0+sha512.abc"\n}\n', "2 pnpm/pnpm 40.21.0"],
  ];
  for (const [file, text, expected] of cases) assert.deepEqual(said(file, text), [expected]);
});

test("a version in a variable is the last one given above, at its own line", () => {
  const step = (tool, version) => `VERSION: ${version}\nrun: curl "https://github.com/${tool}/releases/download/v$VERSION/x_\${VERSION}.tar.gz"\n`;
  assert.deepEqual(said("ci.yml", step("rhysd/actionlint", "40.7.12") + step("zizmorcore/zizmor", '"40.33.1"')), [
    "1 rhysd/actionlint 40.7.12",
    "3 zizmorcore/zizmor 40.33.1",
  ]);
  assert.deepEqual(said("a.sh", 'tool_version=40.10.1\ncurl "https://github.com/a/b/releases/download/${tool_version}/b.tar.xz"'), ["1 a/b 40.10.1"]);
  assert.throws(() => pinned("ci.yml", step("a/b", "40.7.12") + step("c/d", "40.34")), /ci\.yml:3: can't tell which release of c\/d/);
});

test("a pin that can't be read stops the check, so that none goes unseen", () => {
  const unreadable = [
    ["ci.yml", "https://github.com/a/b/releases/download/$TAG/b.zip"],
    ["ci.yml", "https://github.com/a/b/releases/download/v40.2.3-rc.1/b.zip"],
    ["ci.yml", "https://github.com/a/b/releases/download/b-v40.2.3/b.zip"],
    ["ci.yml", "https://github.com/nextest-rs/nextest/releases/download/nextest-runner-40.131.0/b.zip"],
    ["ci.yml", "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-40.9.152-b.1/b.zip"],
    ["ci.yml", "https://github.com/a/b/releases/download/v${{ env.V }}/b.zip"],
    ["ci.yml", "https://github.com/a/b/releases/download/${{ format('v{0}', env.V || 'a/b') }}/b.zip"],
    ["ci.yml", "https://get.helm.sh/helm-v$V-linux-amd64.tar.gz"],
    ["a.Dockerfile", "RUN cargo install cargo-chef --version 40.1 --locked"],
    [".github/workflows/ci.yml", "  tool: cargo-hack@40.6"],
    [".github/workflows/ci.yml", "  tool: cargo-hack@40.6.4-rc.1"],
    [".github/workflows/ci.yml", "  tool: |\n    cargo-hack@40.6.4"],
    [".github/workflows/ci.yml", "  tool: shellcheck@40.6.4"],
    ["apps/desktop/project.yml", "  A:\n    url: https://github.com/a/b\n    from: 40.1.0\n"],
    [".node-version", "lts/*\n"],
  ];
  for (const [file, text] of unreadable) assert.throws(() => pinned(file, text), /can't tell which release/, text);
});

test("a long run of what an expression repeats is read at once", () => {
  const download = "https://github.com/a/b/releases/download/";
  const long = [
    ["ci.yml", (n) => download + "${{{{}}}}".repeat(n)],
    ["ci.yml", (n) => download + "${{".repeat(n)],
    ["ci.yml", (n) => `${download}\${{ ${"}".repeat(n)}`],
    ["ci.yml", (n) => "https://get.helm.sh/helm-".repeat(n)],
    [".github/workflows/ci.yml", (n) => "\n".repeat(n)],
  ];
  // The short run first: an expression whose time multiplies with each repetition fails there instead of never ending in the long one.
  for (const times of [11, 50_000])
    for (const [file, text] of long) {
      const start = performance.now();
      assert.deepEqual(pinned(file, text(times)), []);
      const took = performance.now() - start;
      assert.ok(took < 1000, `${JSON.stringify(text(1))}, ${times} times, took ${Math.round(took)} ms`);
    }
});

test("Kaeso's own releases and tools without a version aren't pins", () => {
  assert.deepEqual(said("install.sh", 'curl "https://github.com/logicplanes/kaeso/releases/download/v$version/release.json"'), []);
  assert.deepEqual(said(".github/workflows/ci.yml", "  tool: cargo-llvm-cov,cargo-nextest\n  run: cargo install sqlx-cli --locked\n"), []);
});

test("withdrawn versions, drafts and previews don't count as releases", () => {
  const index = [
    { vers: "40.1.0", yanked: false, pubtime: daysAgo(20) },
    { vers: "40.2.0", yanked: true, pubtime: daysAgo(10) },
  ];
  assert.deepEqual(cratesReleases(`${index.map((version) => JSON.stringify(version)).join("\n")}\n`), [release("40.1.0", 20)]);
  const node = (tagName, more) => ({ tagName, publishedAt: daysAgo(20), isDraft: false, isPrerelease: false, ...more });
  const nodes = [node("v40.1.0"), node("v40.2.0", { isDraft: true }), node("v40.3.0", { isPrerelease: true })];
  assert.deepEqual(githubReleases({ data: { repository: { releases: { nodes } } } }), [release("v40.1.0", 20)]);
});

test("the newest release is the highest stable version that is old enough", () => {
  const releases = [release("v3.22.2", 18), release("v4.3.3", 18), release("v4.4.0", COOLDOWN_DAYS - 1), release("v5.0.0-rc.1", 30), release("v4.3.2", 41)];
  assert.equal(newest("helm/helm", "4.3.2", releases, NOW).version, "4.3.3");
  assert.equal(newest("helm/helm", "4.3.2", [release("v4.10.0", 9), release("v4.9.0", 9)], NOW).version, "4.10.0");
  assert.equal(newest("pnpm/pnpm", "11.21.0", [release("v12.30.0", 8), release("v11.29.1", 14)], NOW).version, "11.29.1", "pnpm stays on its major version");
  assert.equal(newest("a/b", "1.0.0", [release("v1.1.0", 1)], NOW), undefined, "nothing is old enough yet");
});

test("of a repository that releases several packages, only the pinned one's tags count", () => {
  const releases = [
    release("nextest-runner-0.131.0", 10),
    release("nextest-metadata-0.15.3", 10),
    release("cargo-nextest-0.9.155", COOLDOWN_DAYS - 1),
    release("cargo-nextest-0.9.154", 10),
    release("cargo-nextest-0.9.152-b.1", 41),
    release("cargo-nextest-0.9.99", 200),
  ];
  assert.equal(newest("nextest-rs/nextest", "0.9.99", releases, NOW).version, "0.9.154");
  assert.throws(() => newest("nextest-rs/nextest", "0.9.154", releases.slice(0, 2), NOW), /none of the 2 newest releases of nextest-rs\/nextest/);
});

test("a newer cargo-nextest is written with the checksum of each platform, and nothing else changes", async () => {
  const [amd, arm] = ["a".repeat(64), "b".repeat(64)];
  const file = (version, first, second) =>
    [
      `amd64) triple=x86_64-unknown-linux-gnu; sha=${first} ;;`,
      `arm64) triple=aarch64-unknown-linux-gnu; sha=${second} ;;`,
      `nextest="cargo-nextest-${version}-\${triple}.tar.gz"`,
      `curl "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${version}/\${nextest}"`,
      `other 0.9.154 sha=${"c".repeat(64)}`,
    ].join("\n");
  const sums = { "x86_64-unknown-linux-gnu": amd, "aarch64-unknown-linux-gnu": arm };
  const pin = { tool: "nextest-rs/nextest", version: "0.9.154", to: "0.9.155" };
  const before = file("0.9.154", "1".repeat(64), "2".repeat(64));
  assert.match(report([{ ...pin, file: "a", line: 1, state: "behind", latest: { version: pin.to, published: "2026-12-20" } }]), /--renew` writes it/);
  assert.equal(await renewed(before, pin, async (triple) => `${sums[triple]}  cargo-nextest-0.9.155-${triple}.tar.gz\n`), file("0.9.155", amd, arm));
  await assert.rejects(
    renewed(before, pin, async () => "Not Found"),
    /no checksum for x86_64-unknown-linux-gnu/,
  );
  await assert.rejects(
    renewed(before.replaceAll("sha=", "sum="), pin, async () => amd),
    /can't find cargo-nextest-0\.9\.154 and its checksums/,
  );
});

test("the repository names one version of cargo-nextest, and --renew can read where it stands", async () => {
  const lines = execFileSync("git", ["grep", "-hoE", "cargo-nextest[-@ ]v?[0-9]+\\.[0-9]+\\.[0-9]+", "--", ".", ":!scripts/pinned-tools.test.mjs"], {
    encoding: "utf8",
  });
  const pins = pinsOfTheRepository().filter((pin) => pin.tool === "nextest-rs/nextest");
  assert.deepEqual([...new Set(lines.match(/\d+\.\d+\.\d+/g))], [pins[0].version]);
  for (const pin of pins) {
    const text = readFileSync(pin.file, "utf8");
    const asked = [];
    await renewed(text, { ...pin, to: "40.0.0" }, async (triple) => (asked.push(triple), "a".repeat(64)));
    assert.deepEqual(asked, ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"], pin.file);
  }
});

test("a tool whose releases can't be compared stops the check instead of looking up to date", () => {
  assert.throws(() => newest("a/b", "1.0.0", [], NOW), /none of the 0 newest releases of a\/b/);
  assert.throws(() => newest("a/b", "1.0.0", [release("b-2.0.0", 20)], NOW), /can be compared with 1\.0\.0/);
  assert.throws(() => newest("pnpm/pnpm", "11.21.0", [release("v12.30.0", 20)], NOW), /pnpm\/pnpm/);
});

test("each place that is behind is named, and a held tool only once its date has passed", async () => {
  const pins = [
    { tool: "helm/helm", version: "4.3.2", file: "ci.yml", line: 3 },
    { tool: "helm/helm", version: "4.3.3", file: "release.yml", line: 9 },
    { tool: "docker/compose", version: "5.6.1", file: "updater.Dockerfile", line: 4 },
  ];
  const asked = [];
  const releasesOf = async (tool) => {
    asked.push(tool);
    return [release(tool === "helm/helm" ? "v4.3.3" : "v5.8.1", 27)];
  };
  const held = { "docker/compose": { until: "2027-01-19", why: "a test on a real machine" } };
  const found = await look(pins, { releasesOf, now: NOW, held });
  assert.deepEqual(
    found.map((pin) => pin.state),
    ["behind", "current", "held"],
  );
  assert.deepEqual(asked, ["helm/helm", "docker/compose"], "each tool is asked about once");
  const text = report(found);
  assert.match(text, /^1 of 3 pins are on the newest release/);
  assert.match(text, /\| helm\/helm \| 4\.3\.2 \| 4\.3\.3 \(2026-11-27\) \| `ci\.yml:3` \|/);
  assert.match(text, /held until 2027-01-19: a test on a real machine/);
  const later = await look(pins, { releasesOf, now: Date.parse("2027-01-19"), held });
  assert.equal(later[2].state, "behind");
  assert.doesNotMatch(report(found.slice(1, 2)), /\|/, "nothing to list when nothing is behind");
});

test("the repository's pins are found, and only tools it pins are held", () => {
  const tools = new Set(pinsOfTheRepository().map((pin) => pin.tool));
  const known = [
    "crate cargo-chef",
    "crate cargo-fuzz",
    "docker/compose",
    "google/osv-scanner",
    "helm/helm",
    "kubernetes-sigs/kind",
    "kubernetes/kubernetes",
    "nextest-rs/nextest",
    "nodejs/node",
    "opentofu/opentofu",
    "pnpm/pnpm",
    "rhysd/actionlint",
    "sparkle-project/Sparkle",
    "yannh/kubeconform",
    "yonaskolb/XcodeGen",
    "zizmorcore/zizmor",
  ];
  assert.deepEqual(
    known.filter((tool) => !tools.has(tool)),
    [],
  );
  for (const tool of Object.keys(HELD)) assert.ok(tools.has(tool), `${tool} is held but no longer pinned`);
});

test("the updater's image carries the licence and the notice of the Docker Compose it holds", () => {
  const version = pinsOfTheRepository().find((pin) => pin.tool === "docker/compose").version;
  const folder = new URL("../deploy/licenses/", import.meta.url);
  assert.deepEqual(readdirSync(folder), [`docker-compose-${version}`]);
  // Of the files with these names at github.com/docker/compose under the version's tag. A new version changes both sides.
  const texts = {
    LICENSE: "58d1e17ffe5109a7ae296caafcadfdbe6a7d176f0bc4ab01e12a689b0499d8bd",
    NOTICE: "b7dca0a6b01fa7365e4892877a6321179ee343d72ee87a96cfc222141b99a1e6",
  };
  const held = new URL(`docker-compose-${version}/`, folder);
  const sum = (name) =>
    createHash("sha256")
      .update(readFileSync(new URL(name, held)))
      .digest("hex");
  assert.deepEqual(Object.fromEntries(readdirSync(held).map((name) => [name, sum(name)])), texts);
});

test("no image downloads with ADD, which gives up at a server's first error", () => {
  const files = execFileSync("git", ["ls-files", "--", "*Dockerfile"], { encoding: "utf8" }).split("\n").filter(Boolean);
  assert.ok(files.includes("deploy/updater.Dockerfile"));
  for (const file of files) assert.doesNotMatch(readFileSync(file, "utf8").replaceAll("\\\n", " "), /^\s*ADD\s.*(?:https?:\/\/|git@)/im, file);
});

test("the check runs on a schedule and by hand, never for a pull request", () => {
  const { on, jobs } = parse(readFileSync(new URL("../.github/workflows/pinned-tools.yml", import.meta.url), "utf8"));
  assert.deepEqual(Object.keys(on).sort(), ["schedule", "workflow_dispatch"]);
  assert.deepEqual(jobs["newer-releases"].permissions, { contents: "read" });
});
