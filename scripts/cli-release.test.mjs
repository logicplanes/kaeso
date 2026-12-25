import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { parse } from "yaml";
import {
  CHECKSUMS,
  NOTICES,
  PACKAGING,
  RELEASES,
  TARGETS,
  archiveArtifacts,
  archiveName,
  checksums,
  install,
  manifests,
  manifestsName,
  pack,
  packageNames,
  parseChecksums,
  render,
  serve,
} from "./cli-release.mjs";

const script = join(dirname(fileURLToPath(import.meta.url)), "cli-release.mjs");
const posix = process.platform !== "win32";
const version = "3.4.6";
const sum = (text) => createHash("sha256").update(text).digest("hex");

async function folder(run) {
  const root = mkdtempSync(join(tmpdir(), "kaeso-cli-release-"));
  try {
    return await run(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

// Stands in for the built binary: it answers what packaging and the installer ask a kaeso.
function binary(root, said = version) {
  const path = join(root, "built-kaeso");
  const lines = [
    "#!/bin/sh",
    'case "$1" in',
    `  --version) echo "kaeso ${said}" ;;`,
    '  completions) echo "completions for $2" ;;',
    '  man) mkdir -p "$3" && echo ".TH kaeso 1" > "$3/kaeso.1" && echo ".TH kaeso-upgrade 1" > "$3/kaeso-upgrade.1" ;;',
    "  broken) exit 1 ;;",
    "esac",
  ];
  writeFileSync(path, `${lines.join("\n")}\n`);
  chmodSync(path, 0o755);
  return path;
}

// The installer's own choice on Linux: the gnu build from glibc 2.35 on, the static one otherwise.
function libc() {
  const found = spawnSync("getconf", ["GNU_LIBC_VERSION"], { encoding: "utf8" }).stdout ?? "";
  const [major, minor] = (found.split(" ")[1] ?? "").split(".").map(Number);
  return major > 2 || (major === 2 && minor >= 35) ? "gnu" : "musl";
}

const here = `${process.arch === "arm64" ? "aarch64" : "x86_64"}-${process.platform === "darwin" ? "apple-darwin" : `unknown-linux-${libc()}`}`;

const fakeNotices = (target) => `The kaeso command: third-party notices for ${target}\n`;

function release(root, target = here) {
  const out = join(root, "assets");
  const { name } = pack({ binary: binary(root), version, target, out, notices: fakeNotices });
  writeFileSync(join(out, CHECKSUMS), checksums(out));
  return { out, name };
}

test("every archive is named after its version and target", () => {
  assert.equal(archiveName(version, "aarch64-apple-darwin"), "kaeso-3.4.6-aarch64-apple-darwin.tar.gz");
  assert.equal(archiveName(version, "x86_64-unknown-linux-musl"), "kaeso-3.4.6-x86_64-unknown-linux-musl.tar.gz");
  assert.equal(archiveName("3.5.0-rc.1", "aarch64-pc-windows-msvc"), "kaeso-3.5.0-rc.1-aarch64-pc-windows-msvc.zip");
  assert.deepEqual(packageNames(version, "aarch64-unknown-linux-musl"), { deb: "kaeso-cli-3.4.6-linux-aarch64.deb", rpm: "kaeso-cli-3.4.6-linux-aarch64.rpm" });
  assert.throws(() => archiveName("3.4", here), /3\.4 is not a version/);
  assert.throws(() => archiveName(version, "riscv64gc-unknown-linux-gnu"), /is not a target kaeso is released for/);
  assert.throws(() => packageNames(version, "x86_64-unknown-linux-gnu"), /is not a static Linux build/);
});

test("the Release workflow builds every target the script names, and only those", () => {
  const workflow = readFileSync(join(dirname(script), "../.github/workflows/cli.yml"), "utf8");
  const built = parse(workflow).jobs.archive.strategy.matrix.target;
  assert.deepEqual(built.sort(), [...TARGETS].sort());
});

test("a build takes its own archives, each found exactly once", () => {
  const run = (prefix, from = 1) => TARGETS.map((target, i) => ({ id: from + i, name: `${prefix}cli-${target}`, expired: false }));
  const both = [...run("checks-", 100), ...run("release-", 200), { id: 300, name: "checks-kaeso-downloads", expired: false }];
  assert.equal(archiveArtifacts(both, "release-"), TARGETS.map((_, i) => 200 + i).join(","));
  assert.equal(archiveArtifacts(both, "checks-"), TARGETS.map((_, i) => 100 + i).join(","));
  const twice = [...both, { id: 999, name: "release-cli-aarch64-pc-windows-msvc", expired: false }];
  assert.throws(() => archiveArtifacts(twice, "release-"), /release-cli-aarch64-pc-windows-msvc names 2 artifacts of this run \(\d+, 999\)/);
  const expired = [...both, { id: 999, name: "release-cli-aarch64-pc-windows-msvc", expired: true }];
  assert.equal(archiveArtifacts(expired, "release-"), TARGETS.map((_, i) => 200 + i).join(","));
  assert.equal(archiveArtifacts(twice, "release-", { rerun: true }).split(",")[TARGETS.indexOf("aarch64-pc-windows-msvc")], "999", "a re-run takes the newest");
  assert.throws(
    () =>
      archiveArtifacts(
        twice.filter((a) => a.name !== "release-cli-x86_64-apple-darwin"),
        "release-",
        { rerun: true },
      ),
    /no artifact/,
  );
  const missing = both.filter((a) => a.name !== "release-cli-x86_64-apple-darwin");
  assert.throws(() => archiveArtifacts(missing, "release-"), /this run has no artifact release-cli-x86_64-apple-darwin/);
  assert.throws(() => archiveArtifacts(run("checks-"), "release-"), /this run has no artifact release-cli-/);
});

test("the command prints the ids and fails loudly on a name found twice", () => {
  const artifacts = TARGETS.map((target, i) => ({ id: i + 1, name: `release-cli-${target}`, expired: false }));
  const ok = spawnSync(process.execPath, [script, "artifacts", "release-"], { input: JSON.stringify({ artifacts }), encoding: "utf8" });
  assert.equal(ok.status, 0, ok.stderr);
  assert.equal(ok.stdout.trim(), TARGETS.map((_, i) => i + 1).join(","));
  const twice = JSON.stringify({ artifacts: [...artifacts, { id: 50, name: `release-cli-${TARGETS[0]}`, expired: false }] });
  const refused = spawnSync(process.execPath, [script, "artifacts", "release-"], { input: twice, encoding: "utf8" });
  assert.equal(refused.status, 1);
  assert.match(refused.stderr, /names 2 artifacts of this run/);
  const rerun = spawnSync(process.execPath, [script, "artifacts", "release-", "--rerun"], { input: twice, encoding: "utf8" });
  assert.equal(rerun.status, 0, rerun.stderr);
  assert.equal(rerun.stdout.trim().split(",")[0], "50");
});

test("the Checks and a release upload their archives under names of their own", () => {
  const read = (name) => readFileSync(join(dirname(script), `../.github/workflows/${name}`), "utf8");
  const cli = read("cli.yml");
  assert.match(cli, /name: \$\{\{ inputs\.artifact-prefix \}\}cli-\$\{\{ matrix\.target \}\}/);
  assert.match(cli, /name: \$\{\{ inputs\.artifact-prefix \}\}kaeso-downloads/);
  assert.match(cli, /artifact-prefix:\n(?:.*\n)*?\s+default: checks-/);
  assert.match(cli, /node scripts\/cli-release\.mjs artifacts "\$PREFIX" "\$\{rerun\[@\]\}"/);
  assert.match(cli, /if \[\[ "\$GITHUB_RUN_ATTEMPT" != 1 \]\]; then rerun=\(--rerun\); fi/);
  assert.doesNotMatch(cli, /pattern: /, "archives are downloaded by id, never by a pattern");
  assert.match(read("release.yml"), /uses: \.\/\.github\/workflows\/cli\.yml\n\s+with:\n(?:.*\n)*?\s+artifact-prefix: release-/);
  assert.doesNotMatch(read("release.yml"), /name: kaeso-downloads/, "the release takes its downloads by the id its own build gave them");
  assert.doesNotMatch(read("ci.yml"), /artifact-prefix/, "the Checks keep the default prefix");
});

test("an archive holds the binary, the licence and third-party notices, the completions of five shells and the manual pages", { skip: !posix }, () =>
  folder((root) => {
    const { out, name } = release(root);
    const listed = execFileSync("tar", ["-tzf", join(out, name)], { encoding: "utf8" })
      .trim()
      .split("\n")
      .sort();
    const top = `kaeso-${version}-${here}`;
    assert.deepEqual(
      listed.filter((path) => !path.endsWith("/")),
      [
        "LICENSE",
        NOTICES,
        "completions/_kaeso",
        "completions/kaeso.bash",
        "completions/kaeso.elv",
        "completions/kaeso.fish",
        "completions/kaeso.ps1",
        "kaeso",
        "man/kaeso-upgrade.1",
        "man/kaeso.1",
      ]
        .map((path) => `${top}/${path}`)
        .sort(),
    );
    assert.deepEqual(readdirSync(out).sort(), [CHECKSUMS, name, top].sort());
    assert.equal(readFileSync(join(out, top, NOTICES), "utf8"), fakeNotices(here));
  }),
);

test("a binary of another version is not packed", { skip: !posix }, () =>
  folder((root) => {
    assert.throws(
      () => pack({ binary: binary(root, "3.4.5"), version, target: here, out: join(root, "assets"), notices: fakeNotices }),
      /is "kaeso 3\.4\.5", not kaeso 3\.4\.6/,
    );
  }),
);

test("the checksums list every download in the form sha256sum checks", () =>
  folder((root) => {
    writeFileSync(join(root, "kaeso-3.4.6-x86_64-pc-windows-msvc.zip"), "zip");
    writeFileSync(join(root, "kaeso-3.4.6-aarch64-apple-darwin.tar.gz"), "tar");
    writeFileSync(join(root, "kaeso-cli-3.4.6-linux-x86_64.deb"), "deb");
    writeFileSync(join(root, "release.json"), "{}");
    const text = checksums(root);
    assert.equal(
      text,
      `${sum("tar")}  kaeso-3.4.6-aarch64-apple-darwin.tar.gz\n${sum("zip")}  kaeso-3.4.6-x86_64-pc-windows-msvc.zip\n${sum("deb")}  kaeso-cli-3.4.6-linux-x86_64.deb\n`,
    );
    assert.deepEqual(Object.keys(parseChecksums(text)).length, 3);
    assert.throws(() => checksums(mkdtempSync(join(root, "empty-"))), /holds no kaeso archive/);
  }));

function allSums() {
  return Object.fromEntries(TARGETS.map((target) => [archiveName(version, target), sum(target)]));
}

test("the manifests name the release's archives and their checksums", () =>
  folder((root) => {
    writeFileSync(
      join(root, CHECKSUMS),
      Object.entries(allSums())
        .map(([name, hash]) => `${hash}  ${name}\n`)
        .join(""),
    );
    const out = join(root, "manifests");
    const made = manifests({ version, date: "2026-03-04", assets: root, out });
    assert.deepEqual(made.sort(), [
      "homebrew/kaeso.rb",
      "scoop/kaeso.json",
      "winget/Logicplanes.KaesoCLI.installer.yaml",
      "winget/Logicplanes.KaesoCLI.locale.de-DE.yaml",
      "winget/Logicplanes.KaesoCLI.locale.en-US.yaml",
      "winget/Logicplanes.KaesoCLI.locale.zh-CN.yaml",
      "winget/Logicplanes.KaesoCLI.yaml",
    ]);
    const formula = readFileSync(join(out, "homebrew/kaeso.rb"), "utf8");
    assert.match(formula, /version "3\.4\.6"/);
    assert.ok(formula.includes(`url "${RELEASES}/download/v3.4.6/kaeso-3.4.6-aarch64-apple-darwin.tar.gz"\n      sha256 "${sum("aarch64-apple-darwin")}"`));
    assert.ok(formula.includes(`sha256 "${sum("x86_64-unknown-linux-musl")}"`));
    const scoop = JSON.parse(readFileSync(join(out, "scoop/kaeso.json"), "utf8"));
    assert.equal(scoop.version, version);
    assert.equal(scoop.architecture.arm64.hash, sum("aarch64-pc-windows-msvc"));
    assert.equal(scoop.architecture["64bit"].url, `${RELEASES}/download/v3.4.6/kaeso-3.4.6-x86_64-pc-windows-msvc.zip`);
    assert.equal(scoop.architecture["64bit"].extract_dir, "kaeso-3.4.6-x86_64-pc-windows-msvc");
    const winget = readFileSync(join(out, "winget/Logicplanes.KaesoCLI.installer.yaml"), "utf8");
    assert.ok(winget.includes(`InstallerSha256: ${sum("x86_64-pc-windows-msvc").toUpperCase()}`));
    assert.ok(winget.includes("RelativeFilePath: kaeso-3.4.6-aarch64-pc-windows-msvc\\kaeso.exe"));
    assert.ok(winget.includes("ReleaseDate: 2026-03-04"));
    assert.equal(manifestsName(version), "kaeso-cli-3.4.6-package-manifests.tar.gz");
  }));

test("a manifest is not written for a release that lacks one of its archives", () => {
  const sums = allSums();
  delete sums[archiveName(version, "aarch64-pc-windows-msvc")];
  assert.throws(
    () => render("{{sha256 aarch64-pc-windows-msvc}}", { version, date: "2026-03-04", sums }),
    /kaeso-checksums\.txt lacks kaeso-3\.4\.6-aarch64-pc-windows-msvc\.zip/,
  );
});

test("the installer installs the static build when asked, whatever the system's glibc is", { skip: process.platform !== "linux" }, () =>
  folder(async (root) => {
    const target = here.replace(/-(gnu|musl)$/, "-musl");
    const { out } = release(root, target);
    const server = await serve(out, version);
    try {
      const said = await install({ url: server.url, dir: join(root, "bin"), home: root, target });
      assert.equal(said.stderr, "");
      assert.match(said.stdout, new RegExp(`^==> Downloading kaeso ${version} for ${target}\n`));
    } finally {
      server.close();
    }
  }),
);

test("the installer installs the newest release, says where, and how to go on", { skip: !posix }, () =>
  folder(async (root) => {
    const { out } = release(root);
    const server = await serve(out, version);
    try {
      const dir = join(root, "home/.local/bin");
      const said = await install({ url: server.url, dir: "", home: join(root, "home") });
      assert.equal(said.stderr, "");
      assert.equal(said.code, 0);
      assert.equal(
        said.stdout,
        [
          `==> Downloading kaeso ${version} for ${here}`,
          `==> kaeso ${version} is installed at ${dir}/kaeso`,
          "",
          `${dir} is not on your PATH. Add it for this and every new shell:`,
          "",
          `  export PATH="${dir}:$PATH"`,
          "",
          "Start with: kaeso login kaeso.example.com",
          "Update with: kaeso upgrade",
          "",
        ].join("\n"),
      );
      assert.equal(execFileSync(join(dir, "kaeso"), ["--version"], { encoding: "utf8" }), `kaeso ${version}\n`);
      assert.deepEqual(readdirSync(dir), ["kaeso"]);

      const again = await install({ url: server.url, dir, version: `v${version}`, home: join(root, "home"), path: `${dir}:${process.env.PATH}` });
      assert.equal(again.code, 0);
      assert.equal(
        again.stdout,
        `==> Downloading kaeso ${version} for ${here}\n==> kaeso ${version} is installed at ${dir}/kaeso\n\nStart with: kaeso login kaeso.example.com\nUpdate with: kaeso upgrade\n`,
      );
    } finally {
      server.close();
    }
  }),
);

test("the installer installs nothing when the archive is not the one the release lists", { skip: !posix }, () =>
  folder(async (root) => {
    const { out, name } = release(root);
    writeFileSync(join(out, name), "another archive");
    const server = await serve(out, version);
    try {
      const dir = join(root, "bin");
      const said = await install({ url: server.url, dir, home: root });
      assert.equal(said.code, 1);
      assert.equal(
        said.stderr,
        `kaeso install: ${name} is not the archive the release lists, so nothing was installed. Try again; a download can break on the way.\n`,
      );
      assert.equal(existsSync(dir), false);
    } finally {
      server.close();
    }
  }),
);

test("the installer treats a download with no file as a failure even if curl exits successfully", { skip: !posix }, () =>
  folder(async (root) => {
    const tools = join(root, "tools");
    const dir = join(root, "bin");
    mkdirSync(tools);
    writeFileSync(join(tools, "curl"), "#!/bin/sh\nexit 0\n", { mode: 0o755 });
    const said = await install({ url: RELEASES, dir, version: "9.9.9", home: root, path: `${tools}:${process.env.PATH}` });
    assert.equal(said.code, 1);
    assert.equal(said.stderr, `kaeso install: There is no kaeso 9.9.9 to download. ${RELEASES} lists every release.\n`);
    assert.equal(existsSync(dir), false);
  }),
);

test("the installer says when a release or a download for this machine is missing", { skip: !posix }, () =>
  folder(async (root) => {
    const other = here.startsWith("x86_64") ? here.replace("x86_64", "aarch64") : here.replace("aarch64", "x86_64");
    const { out } = release(root, other);
    const server = await serve(out, version);
    try {
      const missing = await install({ url: server.url, dir: join(root, "bin"), home: root });
      assert.equal(missing.code, 1);
      assert.equal(missing.stderr, `kaeso install: This release has no kaeso for ${here}. ${RELEASES} lists the downloads of every release.\n`);
      const unknown = await install({ url: server.url, dir: join(root, "bin"), version: "9.9.9", home: root });
      assert.equal(unknown.code, 1);
      assert.equal(unknown.stderr, `kaeso install: There is no kaeso 9.9.9 to download. ${RELEASES} lists every release.\n`);
      const plain = await install({ url: "http://kaeso.example.com/releases", dir: join(root, "bin"), home: root });
      assert.equal(plain.code, 1);
      assert.equal(plain.stderr, 'kaeso install: KAESO_DOWNLOAD_URL is "http://kaeso.example.com/releases", which is no https address.\n');
      assert.equal(existsSync(join(root, "bin")), false);
    } finally {
      server.close();
    }
  }),
);

test("the installers explain their options and refuse an unknown one", { skip: !posix }, () => {
  const sh = join(PACKAGING, "install.sh");
  const help = spawnSync("sh", [sh, "--help"], { encoding: "utf8" });
  assert.equal(help.status, 0);
  for (const word of ["--version VERSION", "--dir DIR", "KAESO_DOWNLOAD_URL", "kaeso-checksums.txt"]) assert.ok(help.stdout.includes(word), word);
  const unknown = spawnSync("sh", [sh, "--prefix", "/usr"], { encoding: "utf8" });
  assert.equal(unknown.status, 1);
  assert.equal(unknown.stderr, "kaeso install: Unknown option --prefix. Run with --help to see the options.\n");
});

test("both installers name the same downloads and the same checks", () => {
  const sh = readFileSync(join(PACKAGING, "install.sh"), "utf8");
  const ps = readFileSync(join(PACKAGING, "install.ps1"), "utf8");
  for (const text of [sh, ps]) {
    for (const word of [RELEASES, CHECKSUMS, "KAESO_DOWNLOAD_URL", "KAESO_CLI_VERSION", "KAESO_CLI_DIR", "kaeso login kaeso.example.com", "kaeso upgrade"]) {
      assert.ok(text.includes(word), word);
    }
  }
  const named = new Set([...`${sh}${ps}`.matchAll(/(apple-darwin|unknown-linux-\$\(libc\)|pc-windows-msvc)/g)].map((match) => match[1]));
  assert.deepEqual([...named].sort(), ["apple-darwin", "pc-windows-msvc", "unknown-linux-$(libc)"]);
});

test("the script explains its use", () => {
  const said = spawnSync(process.execPath, [script], { encoding: "utf8" });
  assert.equal(said.status, 2);
  assert.match(said.stderr, /^Usage: cli-release\.mjs package <binary> <version> <target> <out>/);
  const failed = spawnSync(process.execPath, [script, "checksums", join(tmpdir(), "kaeso-cli-release-none")], { encoding: "utf8" });
  assert.equal(failed.status, 1);
  assert.match(failed.stderr, /^cli-release: /);
});
