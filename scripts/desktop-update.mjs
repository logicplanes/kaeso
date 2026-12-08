import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { isVersion } from "./version.mjs";

export const FEED = "desktop-update.json";
export const ARCHITECTURES = ["x86_64", "aarch64"];

const KINDS = [
  { suffix: ".AppImage", os: "linux", installer: "appimage" },
  { suffix: ".deb", os: "linux", installer: "deb" },
  { suffix: ".rpm", os: "linux", installer: "rpm" },
  { suffix: "-setup.exe", os: "windows", installer: "nsis" },
];
const FALLBACK = { linux: "appimage", windows: "nsis" };

const kindOf = (file) => KINDS.find((kind) => file.endsWith(kind.suffix));

export function publishedName(file, version, arch) {
  const kind = kindOf(file);
  if (!kind) throw new Error(`${file} is not a package of the app: expected ${KINDS.map((k) => k.suffix).join(", ")}`);
  if (!ARCHITECTURES.includes(arch)) throw new Error(`${arch} is not an architecture the app is built for: expected ${ARCHITECTURES.join(" or ")}`);
  return `Kaeso-${version}-${kind.os}-${arch}${kind.suffix}`;
}

export function parsePublished(name) {
  const kind = kindOf(name);
  const match = kind && /^Kaeso-(.+)-(linux|windows)-(x86_64|aarch64)$/.exec(name.slice(0, -kind.suffix.length));
  if (!match || match[2] !== kind.os) return null;
  return { version: match[1], os: kind.os, arch: match[3], installer: kind.installer };
}

export function feed({ version, date, repository, packages, notes }) {
  if (!isVersion(version)) throw new Error(`${version} is not a version`);
  const platforms = {};
  for (const { name, signature } of packages) {
    const parsed = parsePublished(name);
    if (!parsed) throw new Error(`${name} is not a package of the app`);
    if (parsed.version !== version) throw new Error(`${name} is not a package of ${version}`);
    if (!signature.trim()) throw new Error(`${name} has no signature; the app refuses an update without one`);
    const entry = { signature: signature.trim(), url: `https://github.com/${repository}/releases/download/v${version}/${name}` };
    platforms[`${parsed.os}-${parsed.arch}-${parsed.installer}`] = entry;
    if (FALLBACK[parsed.os] === parsed.installer) platforms[`${parsed.os}-${parsed.arch}`] = entry;
  }
  if (!Object.keys(platforms).length) throw new Error("no package to offer: the feed would be empty");
  return {
    version,
    // The app shows what's new from the release's notes before it asks to install; without them, the release's page.
    notes: notes?.trim() || `https://github.com/${repository}/releases/tag/v${version}`,
    pub_date: date,
    platforms: Object.fromEntries(Object.entries(platforms).sort(([a], [b]) => a.localeCompare(b))),
  };
}

// Tauri writes each package to <bundles>/<kind>/; deeper folders hold its tools, among them linuxdeploy's own AppImages.
function files(folder) {
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .flatMap((kind) =>
      readdirSync(join(folder, kind.name), { withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => join(folder, kind.name, entry.name)),
    );
}

export function collect({ bundles, out, version, arch }) {
  mkdirSync(out, { recursive: true });
  const found = files(bundles).filter((file) => kindOf(file));
  if (!found.length) throw new Error(`${bundles} holds no package of the app`);
  const taken = new Map();
  return found.sort().map((file) => {
    const name = publishedName(file, version, arch);
    if (taken.has(name)) throw new Error(`${taken.get(name)} and ${file} would both be published as ${name}`);
    taken.set(name, file);
    copyFileSync(file, join(out, name));
    if (files(bundles).includes(`${file}.sig`)) copyFileSync(`${file}.sig`, join(out, `${name}.sig`));
    return name;
  });
}

export function feedOf({ folder, version, date, repository, notes }) {
  const names = readdirSync(folder).filter((name) => parsePublished(name));
  const packages = names.sort().map((name) => {
    let signature = "";
    try {
      signature = readFileSync(join(folder, `${name}.sig`), "utf8");
    } catch {
      throw new Error(`${name}.sig is missing; the app refuses an update without a signature`);
    }
    return { name, signature };
  });
  return feed({ version, date, repository, packages, notes });
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [command, ...rest] = process.argv.slice(2);
  try {
    if (command === "collect" && rest.length === 4) {
      const [bundles, out, version, arch] = rest;
      for (const name of collect({ bundles, out, version, arch })) console.log(name);
    } else if (command === "feed" && (rest.length === 3 || rest.length === 4)) {
      const [folder, version, repository, notesFile] = rest;
      const notes = notesFile ? readFileSync(notesFile, "utf8") : undefined;
      writeFileSync(join(folder, FEED), `${JSON.stringify(feedOf({ folder, version, date: new Date().toISOString(), repository, notes }), null, 2)}\n`);
      console.log(join(folder, FEED));
    } else {
      console.error(
        "Usage: desktop-update.mjs collect <bundles> <out> <version> <x86_64|aarch64>\n       desktop-update.mjs feed <folder> <version> <owner/repository> [<notes.md>]",
      );
      process.exit(2);
    }
  } catch (error) {
    console.error(`error: ${error.message}`);
    process.exit(1);
  }
}
