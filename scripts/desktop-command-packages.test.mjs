import assert from "node:assert/strict";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { execFileSync } from "node:child_process";
import { CHECKSUMS, NOTICES, archiveName, checksums, folderName, tar } from "./cli-release.mjs";
import { carried, check } from "./desktop-command.mjs";

const version = "1.2.3";
const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

function inFolder(run) {
  const root = mkdtempSync(join(tmpdir(), "desktop-command-"));
  try {
    run(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

function archived(root, target, program) {
  const archives = join(root, "archives");
  const folder = join(root, "made", folderName(version, target));
  mkdirSync(archives);
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, program), "a program");
  chmodSync(join(folder, program), 0o755);
  writeFileSync(join(folder, NOTICES), "notices");
  const name = archiveName(version, target);
  const format = name.endsWith(".zip") ? ["-a", "-c", "-f"] : ["-c", "-z", "-f"];
  execFileSync(tar(), [...format, join(archives, name), folderName(version, target)], { cwd: join(root, "made") });
  writeFileSync(join(archives, CHECKSUMS), checksums(archives));
  return archives;
}

for (const [target, program] of [
  ["x86_64-unknown-linux-musl", "kaeso"],
  ["x86_64-pc-windows-msvc", "kaeso.exe"],
]) {
  // GNU tar writes no zip.
  const skip = program.endsWith(".exe") && process.platform !== "win32";
  test(`the app carries the released command for ${target} and its notices`, { skip }, () =>
    inFolder((root) => {
      const out = join(root, "out");
      const config = carried({ archives: archived(root, target, program), version, target, out, ask: () => `kaeso ${version}` });
      const folder = join(out, folderName(version, target));
      const command = join(folder, program);
      const notices = { [join(folder, NOTICES)]: "licenses/THIRD-PARTY-NOTICES-command.txt" };
      const linux = {
        deb: { files: { "/usr/lib/Kaeso/command/kaeso": command } },
        rpm: { files: { "/usr/lib/Kaeso/command/kaeso": command } },
        appimage: { files: { "/usr/share/Kaeso/command/kaeso": command } },
      };
      const expected = program === "kaeso" ? { resources: notices, linux } : { resources: { [command]: "command/kaeso.exe", ...notices } };
      assert.deepEqual(config, { bundle: expected });
      assert.equal(readFileSync(command, "utf8"), "a program");
    }),
  );
}

test("an archive with another checksum isn't unpacked, nor is one of another version carried", () =>
  inFolder((root) => {
    const target = "x86_64-unknown-linux-musl";
    const archives = archived(root, target, "kaeso");
    const out = join(root, "out");
    assert.throws(() => carried({ archives, version, target, out, ask: () => "kaeso 1.2.4" }), /holds "kaeso 1\.2\.4", not kaeso 1\.2\.3/);
    rmSync(out, { recursive: true });
    writeFileSync(join(archives, CHECKSUMS), `${"0".repeat(64)}  ${archiveName(version, target)}\n`);
    assert.throws(() => carried({ archives, version, target, out }), /isn't the archive/);
    writeFileSync(join(archives, CHECKSUMS), "");
    assert.throws(() => carried({ archives, version, target, out }), /isn't the archive/);
    assert.ok(!existsSync(out));
  }));

test("no package leaves without the command, or with another one", () =>
  inFolder((root) => {
    const target = "x86_64-unknown-linux-musl";
    const out = join(root, "out");
    const packages = join(root, "packages");
    carried({ archives: archived(root, target, "kaeso"), version, target, out, ask: () => `kaeso ${version}` });
    mkdirSync(packages);
    const checked = (inside) => {
      const unpack = (kind, _file, to) => {
        const folder = join(to, kind === ".deb" ? "usr/lib/Kaeso/command" : "squashfs-root/usr/share/Kaeso/command");
        mkdirSync(folder, { recursive: true });
        if (inside[kind] !== undefined) writeFileSync(join(folder, "kaeso"), inside[kind]);
      };
      return check({ packages, version, target, out, unpack });
    };
    const own = "a program";
    assert.throws(() => checked({}), /there is no \.deb/);
    for (const name of ["Kaeso.deb", "Kaeso.AppImage"]) writeFileSync(join(packages, name), "");
    assert.deepEqual(checked({ ".deb": own, ".AppImage": own }), ["Kaeso.deb", "Kaeso.AppImage"]);
    assert.throws(() => checked({ ".deb": own }), /Kaeso\.AppImage carries no kaeso command/);
    assert.throws(() => checked({ ".deb": "another", ".AppImage": own }), /Kaeso\.deb carries another kaeso command/);
  }));

test("the app looks for the command where its packages put it, and never on the PATH", () => {
  const config = JSON.parse(read("apps/desktop-windows-linux/src-tauri/tauri.conf.json"));
  assert.equal(config.bundle.externalBin, undefined, "Tauri puts an external binary into /usr/bin, where the kaeso-cli package has its own");
  assert.match(read("apps/desktop-windows-linux/src-tauri/nsis/hooks.nsh"), /Rename "\$INSTDIR\\command\\kaeso\.exe"/);
  assert.equal(config.bundle.windows.nsis.installerHooks, "nsis/hooks.nsh");
});

test("pull requests and releases build the app's packages with the command", () => {
  const ci = read(".github/workflows/ci.yml");
  assert.equal(ci.match(/COMMAND="\$\(node scripts\/desktop-command\.mjs /g)?.length, 2);
  assert.equal(ci.match(/app build --ci --bundles \S+ --config "\$NOTICES" --config "\$COMMAND"/g)?.length, 2);
  const release = read(".github/workflows/release.yml");
  assert.match(release, /COMMAND="\$\(node scripts\/desktop-command\.mjs "\$RUNNER_TEMP\/cli" "\$VERSION" "\$COMMAND_TARGET" /);
  assert.match(release, /--config "\$COMMAND"/);
  for (const workflow of [ci, ci.slice(ci.indexOf("  desktop-windows:")), release])
    assert.match(workflow, /desktop-command\.mjs check "\$RUNNER_TEMP\/packages" /);
});
