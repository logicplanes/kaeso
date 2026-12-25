// The licences of the third-party code a Kaeso release file is built from, which MIT, ISC, BSD and Apache-2.0 ask
// every copy, a binary or a bundle included, to carry: the crates of a binary, through `kaeso-notices`, and the npm
// packages of an app's build, each with the licence files it publishes and every distinct text once.
//
//   node scripts/notices.mjs npm <title> <workspace package> > THIRD-PARTY-NOTICES.txt
//   node scripts/notices.mjs app <folder>     the app for Windows and Linux: both files, and its bundle's --config
import { execFileSync } from "node:child_process";
import { closeSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const TEXTS = join(ROOT, "crates/kaeso-notices/texts/");
const BIG = { encoding: "utf8", maxBuffer: 1 << 28 };
const STANDARD = ["MIT", "Apache-2.0", "BSD-3-Clause", "ISC", "MPL-2.0", "BSL-1.0"];

export const isLicenceFile = (name) => /^(licen[cs]es?|copying|notice|copyright|unlicense)([-._].*)?$/i.test(name) && !/\.(js|ts|json|html)$/i.test(name);

const licenceIds = (expression) =>
  (expression ?? "").split(/[\s()/]+/).filter((word) => word && !["AND", "OR", "WITH"].includes(word) && !word.endsWith("-exception"));

function readDir(dir) {
  return readdirSync(dir)
    .filter((name) => isLicenceFile(name) && statSync(join(dir, name)).isFile())
    .map((name) => [name, readFileSync(join(dir, name), "utf8")]);
}

const authorOf = (author) => (typeof author === "string" ? author : author?.name);

const versionIn = (path) => JSON.parse(readFileSync(join(path, "package.json"), "utf8")).version;

/**
 * One package per name and version, from `pnpm licenses list --json`, sorted by name. A version installed with different
 * peers has a folder for each, so its place in the list doesn't say which version a folder holds.
 */
export function packagesOf(listed, versionAt = versionIn) {
  const out = [];
  for (const packages of Object.values(listed))
    for (const p of packages) {
      const folders = p.paths.map((path) => ({ path, version: versionAt(path) }));
      for (const version of p.versions) {
        const path = folders.find((folder) => folder.version === version)?.path;
        if (!path) throw new Error(`pnpm lists no folder of ${p.name} ${version}`);
        out.push({ name: p.name, version, license: p.license, author: authorOf(p.author), homepage: p.homepage, path });
      }
    }
  return out.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
}

/** The notices as one text file, in the format `kaeso-notices` writes for crates. */
export function render(title, packages, read = readDir, standard = (id) => readFileSync(join(TEXTS, `${id}.txt`), "utf8")) {
  const texts = [];
  const numbers = new Map();
  const lines = [];
  for (const p of packages) {
    let files = read(p.path).sort(([a], [b]) => a.localeCompare(b));
    if (files.length === 0) {
      const id = licenceIds(p.license).find((known) => STANDARD.includes(known));
      if (!id) throw new Error(`${p.name} ${p.version} publishes no licence file, and there is no standard text for ${p.license}`);
      files = [[`${id}, standard text`, `Copyright (c) ${p.author ?? `the ${p.name} authors`}\n\n${standard(id).trimEnd()}`]];
    }
    const refs = [];
    for (const [name, raw] of files) {
      const text = raw.replaceAll("\r\n", "\n").trimEnd();
      const key = text.split(/\s+/).join(" ");
      if (!numbers.has(key)) {
        texts.push([`${p.name} ${p.version}, ${name}`, text]);
        numbers.set(key, texts.length);
      }
      refs.push(`[${numbers.get(key)}]`);
    }
    lines.push(`${p.name} ${p.version}: ${p.license ?? "see its licence file"}${p.homepage ? `, ${p.homepage}` : ""}; ${refs.join(" ")}`);
  }
  const rule = "=".repeat(78);
  return [
    `${title}\n`,
    `This program is built with the ${packages.length} third-party npm packages below, each under its own licence. Each line names the\nlicence texts the package publishes, which follow the list, each once. Kaeso itself is under the MIT License; see\nLICENSE and NOTICE.md.\n`,
    ...lines,
    ...texts.map(([from, text], i) => `\n${rule}\n[${i + 1}] ${from}\n${rule}\n\n${text}`),
    "",
  ].join("\n");
}

function withFile(path, flags, use) {
  const file = openSync(path, flags);
  try {
    return use(file);
  } finally {
    closeSync(file);
  }
}

/** The crates' notices of a workspace package for a target, written by `kaeso-notices` from `cargo metadata`. */
export function crateNotices({ title, root, target, manifestPath = join(ROOT, "Cargo.toml") }) {
  // Through a file: on macOS, the pipe of `input` now and then never ends for the program that reads it, which then waits
  // for ever: https://github.com/nodejs/node/issues/67280
  const folder = mkdtempSync(join(tmpdir(), "kaeso-notices-"));
  try {
    const metadata = join(folder, "metadata.json");
    withFile(metadata, "w", (file) =>
      execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--manifest-path", manifestPath, "--filter-platform", target], {
        stdio: ["ignore", file, "inherit"],
      }),
    );
    return withFile(metadata, "r", (file) =>
      execFileSync("cargo", ["run", "--quiet", "--locked", "--manifest-path", join(ROOT, "Cargo.toml"), "-p", "kaeso-notices", "--", title, root], {
        ...BIG,
        stdio: [file, "pipe", "inherit"],
      }),
    );
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** The npm packages' notices of a workspace package and the workspace packages it uses. On Windows pnpm is a .cmd shim, which only a shell runs. */
export function npmNotices(title, workspacePackage) {
  const listed = JSON.parse(
    execFileSync("pnpm", ["--filter", `${workspacePackage}...`, "licenses", "list", "--prod", "--json"], {
      ...BIG,
      cwd: ROOT,
      shell: process.platform === "win32",
    }),
  );
  return render(title, packagesOf(listed));
}

export const host = () => execFileSync("cargo", ["-vV"], BIG).match(/^host: (\S+)$/m)[1];

/** The two notices of the app for Windows and Linux in a folder, and the bundle settings that put them in its licenses folder. */
export function appNotices(folder, { crates = crateNotices, npm = npmNotices, target = host } = {}) {
  const title = "Kaeso, the app for Windows and Linux: third-party notices";
  mkdirSync(folder, { recursive: true });
  const files = {
    "THIRD-PARTY-NOTICES.txt": crates({
      title,
      root: "kaeso-desktop",
      target: target(),
      manifestPath: join(ROOT, "apps/desktop-windows-linux/src-tauri/Cargo.toml"),
    }),
    "THIRD-PARTY-NOTICES-npm.txt": npm(title, "kaeso-desktop"),
  };
  const resources = {};
  for (const [name, text] of Object.entries(files)) {
    writeFileSync(join(folder, name), text);
    resources[join(folder, name)] = `licenses/${name}`;
  }
  return { bundle: { resources } };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [command, ...rest] = process.argv.slice(2);
  if (command === "npm" && rest.length === 2) process.stdout.write(npmNotices(...rest));
  else if (command === "app" && rest.length === 1) process.stdout.write(JSON.stringify(appNotices(rest[0])));
  else {
    console.error("usage: node scripts/notices.mjs npm <title> <workspace package> | app <folder>");
    process.exit(2);
  }
}
