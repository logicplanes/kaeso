// The kaeso command that the app for Windows and Linux carries: unpacks the archive a release publishes, once its checksum
// fits, and prints the bundle settings that put the command and its notices into the app's packages. `check` then looks into
// the finished packages, so that none leaves without the very command of that archive.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { CHECKSUMS, NOTICES, archiveName, folderName, parseChecksums, tar } from "./cli-release.mjs";

const sum = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");
const said = (program) => execFileSync(program, ["--version"], { encoding: "utf8" }).trim();

export function carried({ archives, version, target, out, ask = said }) {
  const name = archiveName(version, target);
  const expected = parseChecksums(readFileSync(join(archives, CHECKSUMS), "utf8"))[name];
  if (sum(join(archives, name)) !== expected) throw new Error(`${name} isn't the archive ${CHECKSUMS} names`);
  mkdirSync(out, { recursive: true });
  execFileSync(tar(), ["-x", "-f", name, "-C", resolve(out)], { cwd: archives });
  const folder = join(resolve(out), folderName(version, target));
  const program = target.includes("windows") ? "kaeso.exe" : "kaeso";
  const answer = ask(join(folder, program));
  if (answer !== `kaeso ${version}`) throw new Error(`${name} holds "${answer}", not kaeso ${version}`);
  const command = join(folder, program);
  const notices = { [join(folder, NOTICES)]: "licenses/THIRD-PARTY-NOTICES-command.txt" };
  if (target.includes("windows")) return { bundle: { resources: { [command]: `command/${program}`, ...notices } } };
  const beside = { files: { "/usr/lib/Kaeso/command/kaeso": command } };
  // linuxdeploy gives every program under an AppImage's usr/lib a library path, which breaks a static one: it then crashes at
  // its start.
  const apart = { files: { "/usr/share/Kaeso/command/kaeso": command } };
  return { bundle: { resources: notices, linux: { deb: beside, rpm: beside, appimage: apart } } };
}

// How each package gives its command out. The rpm is written from the same list of files as the deb.
const quiet = { stdio: ["ignore", "ignore", "inherit"] };
const PACKAGES = {
  ".deb": { command: "usr/lib/Kaeso/command/kaeso", unpack: (file, to) => execFileSync("dpkg-deb", ["-x", file, to], quiet) },
  ".AppImage": {
    command: "squashfs-root/usr/share/Kaeso/command/kaeso",
    unpack: (file, to) => execFileSync(file, ["--appimage-extract", "usr/share/Kaeso/command/*"], { ...quiet, cwd: to }),
  },
  ".exe": { command: "command/kaeso.exe", unpack: (file, to) => execFileSync("7z", ["x", "-y", `-o${to}`, file, "command"], quiet) },
};

export function check({ packages, version, target, out, unpack = (kind, file, to) => PACKAGES[kind].unpack(file, to) }) {
  const command = join(resolve(out), folderName(version, target), target.includes("windows") ? "kaeso.exe" : "kaeso");
  const expected = sum(command);
  const kinds = target.includes("windows") ? [".exe"] : [".deb", ".AppImage"];
  return kinds.map((kind) => {
    const name = readdirSync(packages).find((file) => file.endsWith(kind));
    if (!name) throw new Error(`there is no ${kind} in ${packages}`);
    const to = mkdtempSync(join(tmpdir(), "desktop-command-"));
    try {
      unpack(kind, resolve(packages, name), to);
      const inside = join(to, PACKAGES[kind].command);
      if (!existsSync(inside)) throw new Error(`${name} carries no kaeso command`);
      if (sum(inside) !== expected) throw new Error(`${name} carries another kaeso command than ${archiveName(version, target)}`);
    } finally {
      rmSync(to, { recursive: true, force: true });
    }
    return name;
  });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const checks = process.argv[2] === "check";
  const [from, version, target, out, ...rest] = process.argv.slice(checks ? 3 : 2);
  if (!out || rest.length) {
    console.error("usage: node scripts/desktop-command.mjs <archives> <version> <target> <out>");
    console.error("       node scripts/desktop-command.mjs check <packages> <version> <target> <out>");
    process.exit(2);
  }
  try {
    if (checks) for (const name of check({ packages: from, version, target, out })) console.log(`${name} carries kaeso ${version}`);
    else process.stdout.write(JSON.stringify(carried({ archives: from, version, target, out })));
  } catch (error) {
    console.error(`error: ${error.message}`);
    process.exit(1);
  }
}
