import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";

const root = fileURLToPath(new URL("..", import.meta.url));
const script = join(root, "deploy/gateway-profile.sh");
const read = (path) => readFileSync(join(root, path), "utf8");
const work = mkdtempSync(join(tmpdir(), "gateway-profile-"));
after(() => rmSync(work, { recursive: true, force: true }));

// The script runs in the Linux image that builds the gateway, with its bash and coreutils.
const linux = { skip: process.platform !== "linux" };

const COMPILER = "rustc 1.2.3 (abc 2026-01-01)";
const ran = Array.from({ length: 10 }, (_, i) => `ran_${i}`);
const CATALOGUE = JSON.stringify({ models: ran });

function executable(path, text) {
  writeFileSync(path, `#!/usr/bin/env bash\nset -euo pipefail\n${text}`);
  chmodSync(path, 0o755);
}

// A folder with a gateway's source, a compiler that finds the functions in $FOUND in the profile, and a profile
// recorded for exactly that. `llvm-profdata` prints the profile itself, which is written in its text form.
function setting(name) {
  const dir = join(work, name);
  const [source, bin, profile] = ["source", "sysroot/lib/bin", "profile"].map((d) => join(dir, d));
  for (const d of [
    join(source, "crates/kaeso-instance/src"),
    join(source, "crates/kaeso-core/data"),
    join(source, ".sqlx"),
    bin,
    join(dir, "sysroot/lib/lib"),
    profile,
  ])
    mkdirSync(d, { recursive: true });
  for (const file of ["Cargo.toml", "Cargo.lock", ".sqlx/query.json", "crates/kaeso-instance/src/main.rs"]) writeFileSync(join(source, file), file);
  writeFileSync(join(source, "crates/kaeso-core/data/kpmr.json"), CATALOGUE);
  executable(
    join(bin, "rustc"),
    `case "$*" in
  -vV) printf '%s\\n' "\${COMPILER:-${COMPILER}}" "host: \${HOST:-x86_64-unknown-linux-gnu}" "LLVM version: 23.1.5" ;;
  "--print target-libdir") echo "${dir}/sysroot/lib/lib" ;;
  *) for f in $FOUND; do printf 'pgo-view-counts: %s\\nblock-frequency-info: %s\\n - : float = 1.0, int = 8, count = 6\\n\\n' "$f" "$f" >&2; done
     echo "warning: something else" >&2; echo artifact; exit "\${RUSTC_EXIT:-0}" ;;
esac
`,
  );
  executable(join(bin, "llvm-profdata"), `cat "\${@: -1}"\n`);
  executable(join(bin, "rustup"), "");
  executable(join(bin, "size"), `printf '%s\\n' "$3  :" "section size addr" ".text.unlikely 7 0" ".text 104857600 64" ".rodata 9 0"\n`);
  executable(
    join(bin, "cargo"),
    `echo "$*|\${RUSTFLAGS:-}|\${CARGO_BUILD_TARGET:-}"\nif [[ -n "\${RUSTC_WRAPPER:-}" ]]; then "$RUSTC_WRAPPER" rustc --crate-name kaeso; fi\n`,
  );

  const functions = [...ran.map((f) => [f, 7]), ["gateway.rs;local_ran", 3], ["never_ran", 0]];
  const text = `:ir\n${functions.map(([f, n]) => `${f}\n# Func Hash:\n42\n# Num Counters:\n2\n# Counter Values:\n0\n${n}\n# Num Value Kinds:\n1\n`).join("\n")}\n`;
  const run = (args, env = {}) =>
    spawnSync("bash", [script, ...args], {
      cwd: source,
      encoding: "utf8",
      env: {
        HOME: dir,
        PATH: `${bin}${delimiter}${process.env.PATH}`,
        PROFILE: "dist",
        KAESO_PROFILE_DIR: profile,
        KAESO_PROFILE_MATCHED: join(dir, "matched"),
        FOUND: "",
        ...env,
      },
    });
  const record = (content = text) => {
    const sha256 = createHash("sha256").update(content).digest("hex");
    writeFileSync(join(profile, "gateway.profdata"), content);
    writeFileSync(join(profile, "gateway-profile.txt"), `${run(["identity", "."]).stdout}sha256=${sha256}\n`);
    return sha256;
  };
  return { dir, source, profile, run, record };
}

function refused(result, why) {
  assert.notEqual(result.status, 0, "the build goes on");
  assert.match(result.stderr, why);
}

test("a build without a profile runs cargo as it is, and only a release's needs one", linux, () => {
  const { run } = setting("plain");
  for (const env of [{ PROFILE: "release" }, { PROFILE: "pr", PGO: "" }, { PROFILE: "dist", PGO: "none" }]) {
    assert.equal(run(["verify", "."], env).status, 0);
    assert.equal(run(["cargo", "build"], env).stdout, "build||\n");
    assert.equal(run(["check"], env).status, 0);
  }
  refused(run(["verify", "."], { PROFILE: "dist" }), /needs a recorded profile/);
});

test("on arm64 only the build that records asks the linker for closer stubs", linux, () => {
  const { run, record } = setting("stubs");
  const HOST = "aarch64-unknown-linux-gnu";
  const closer = "-Clink-arg=-Wl,--stub-group-size=67108864";
  const flags = (env) => run(["cargo", "build"], env).stdout.split("|")[1];
  assert.equal(flags({ PGO: "record", HOST }), `-Cprofile-generate=/nonexistent ${closer}`);
  assert.equal(flags({ PGO: "record" }), "-Cprofile-generate=/nonexistent");
  assert.doesNotMatch(flags({ PGO: record(), HOST }), /stub-group/);
  assert.equal(flags({ PGO: "none", HOST }), "");
});

test("every build says how much of a call's reach on arm64 its code takes", linux, () => {
  const { source, run } = setting("reach");
  mkdirSync(join(source, "target/dist"), { recursive: true });
  writeFileSync(join(source, "target/dist/kaeso-instance"), `code ${CATALOGUE} names`);
  for (const PGO of ["none", "record"]) {
    const said = run(["check"], { PGO });
    assert.equal(said.status, 0, said.stderr);
    assert.match(said.stdout, new RegExp(`\\(PGO=${PGO}\\) takes 100 of the 128 MB`));
  }
});

test("a build whose gateway holds the model catalogue twice, or not where it can be found, stops", linux, () => {
  const { source, run } = setting("catalogue");
  mkdirSync(join(source, "target/dist"), { recursive: true });
  for (const [times, held] of [
    [0, "code"],
    [2, `${CATALOGUE}\0${CATALOGUE}`],
  ]) {
    writeFileSync(join(source, "target/dist/kaeso-instance"), held);
    refused(run(["check"], { PGO: "none" }), new RegExp(`catalogue ${times} times instead of once`));
  }
});

test("a profile recorded for this source, compiler and architecture is taken", linux, () => {
  const { run, record } = setting("fits");
  const PGO = record();
  const verified = run(["verify", "."], { PGO });
  assert.equal(verified.status, 0, verified.stderr);
});

test("a missing, empty or exchanged profile stops the build", linux, () => {
  const { run, record, profile } = setting("missing");
  const PGO = record();
  writeFileSync(join(profile, "gateway.profdata"), "another");
  refused(run(["verify", "."], { PGO }), /isn't the profile with the SHA-256/);
  const other = createHash("sha256").update("another").digest("hex");
  refused(run(["verify", "."], { PGO: other }), /describes another profile/);
  writeFileSync(join(profile, "gateway.profdata"), "");
  refused(run(["verify", "."], { PGO }), /no recorded profile/);
  rmSync(join(profile, "gateway.profdata"));
  refused(run(["verify", "."], { PGO }), /no recorded profile/);
  refused(run(["verify", "."], { PGO: "yes" }), /not yes/);
});

test("a profile of another source, compiler, architecture or Cargo profile stops the build", linux, () => {
  const { run, record, source, profile } = setting("other");
  const PGO = record();
  refused(run(["verify", "."], { PGO, COMPILER: "rustc 1.2.4 (def 2026-02-01)" }), /recorded for something else/);
  refused(run(["verify", "."], { PGO, PROFILE: "release" }), /recorded for something else/);
  const described = readFileSync(join(profile, "gateway-profile.txt"), "utf8");
  writeFileSync(join(profile, "gateway-profile.txt"), described.replace("x86_64", "aarch64"));
  refused(run(["verify", "."], { PGO }), /recorded for something else/);
  writeFileSync(join(profile, "gateway-profile.txt"), described);
  writeFileSync(join(source, "crates/kaeso-instance/src/main.rs"), "changed");
  refused(run(["verify", "."], { PGO }), /recorded for something else/);
});

test("the build stops unless the compiler found nearly every function the recording ran", linux, () => {
  const { run, record } = setting("matched");
  const PGO = record();
  const build = (found) => {
    const built = run(["cargo", "build"], { PGO, FOUND: found.join(" ") });
    assert.equal(built.status, 0, built.stderr);
    assert.match(built.stdout, /^build\|-Cprofile-use=\S+gateway\.profdata -Cllvm-args=-pgo-view-counts=text\|x86_64-unknown-linux-gnu\nartifact\n$/);
    assert.equal(built.stderr, "warning: something else\n", "the counts stay out of the build's output");
    return run(["check"], { PGO });
  };
  const all = build([...ran, "local_ran"]);
  assert.equal(all.status, 0, all.stderr);
  assert.match(all.stdout, /11 of the 11 functions/);
  refused(build(ran.slice(0, 8)), /less than 95% of the profile fits/);
  refused(build([]), /less than 95% of the profile fits/);
});

test("a compile that fails still fails behind the filter", linux, () => {
  const { dir, run, record } = setting("failing");
  const PGO = record();
  mkdirSync(join(dir, "matched"));
  assert.equal(run(["rustc", "--crate-name", "kaeso"], { PGO, RUSTC_EXIT: "101" }).status, 101);
});

const release = parse(read(".github/workflows/release.yml"));
const trial = parse(read(".github/workflows/gateway-trial.yml"));
const recording = parse(read(".github/workflows/gateway-profile.yml"));
const buildStep = (job) => job.steps.find((s) => s.uses?.startsWith("docker/build-push-action@"));

test("a release tags nothing and builds no gateway before its profile is recorded", () => {
  assert.equal(release.jobs["gateway-profile"].uses, "./.github/workflows/gateway-profile.yml");
  assert.equal(release.jobs["gateway-profile"].with.release, true);
  for (const job of ["tag", "image"]) assert.ok(release.jobs[job].needs.includes("gateway-profile"), job);
});

test("the release and the trial build the gateway with the profile's checksum", () => {
  const released = buildStep(release.jobs.image).with;
  assert.match(released["build-args"], /'gateway' && 'PROFILE=dist'/);
  assert.match(released["build-args"], /'gateway' && format\('PGO=\{0\}', steps\.profile\.outputs\.sha256\)/);
  assert.match(released["build-contexts"], /'gateway' && format\('profile=\{0\}\/profile', runner\.temp\)/);
  const tried = buildStep(trial.jobs.profiled).with;
  assert.equal(tried["build-args"], "PROFILE=dist\nPGO=${{ steps.profile.outputs.sha256 }}\n");
  assert.equal(tried["build-contexts"], "profile=${{ runner.temp }}/profile");
  const checksum = (job) => job.steps.find((s) => s.id === "profile").run;
  assert.equal(checksum(release.jobs.image), checksum(trial.jobs.profiled));
});

test("the job that records reads the source and hands over the profile, nothing else", () => {
  const { record } = recording.jobs;
  assert.deepEqual(record.permissions, { contents: "read" });
  assert.equal(record.environment, undefined);
  assert.doesNotMatch(read(".github/workflows/gateway-profile.yml"), /secrets|github\.token/);
  assert.equal(record.steps.at(-1).with.path, "${{ runner.temp }}/recording/profile");
  assert.match(read("scripts/record-gateway-profile.sh"), /docker network create --internal/);
});

test("no other build asks for a profile", () => {
  const others = readdirSync(join(root, ".github/workflows")).filter((f) => !["release.yml", "gateway-trial.yml"].includes(f));
  for (const file of others) assert.doesNotMatch(read(`.github/workflows/${file}`), /PGO|PROFILE=dist/, file);
  assert.doesNotMatch(read("deploy/compose.dev.yaml"), /PGO|PROFILE/);
});
