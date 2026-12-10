// The date each page of a site last changed, for its sitemap's <lastmod>. The production build runs from a shallow
// clone of a release tag, without history, so the dates live in a committed manifest: page → hash of its content, the
// day that hash last changed and the version current then. The site's checks fail when a page no longer matches it.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

export const contentHash = (text) => createHash("sha256").update(text).digest("base64url").slice(0, 22);

export const today = (now = new Date()) => now.toISOString().slice(0, 10);

const DATE = /^\d{4}-\d{2}-\d{2}$/;
const VERSION = /^\d+\.\d+\.\d+(-[\w.]+)?$/;
const ENTRY_LINE = /^\s*("(?:[^"\\]|\\.)*"): (\{.*\}),?\s*$/;

// Each entry is one line, so a merge conflict still leaves whole entries: they are read line by line, and of two for
// the same page the later date wins. The site's check then names the conflict, and its command writes the file clean.
function parse(text, file, command) {
  try {
    return { manifest: JSON.parse(text), conflicted: false };
  } catch {
    if (!/^(<{7}|={7}|>{7})/m.test(text))
      throw new Error(`${file} is not JSON; restore it from git, or date every page from history with \`${command} --seed\``);
  }
  const manifest = {};
  for (const line of text.split("\n")) {
    const m = ENTRY_LINE.exec(line);
    if (!m) continue;
    const page = JSON.parse(m[1]);
    const entry = JSON.parse(m[2]);
    if (!manifest[page] || entry.date > manifest[page].date) manifest[page] = entry;
  }
  return { manifest, conflicted: true };
}

export function readLastmod(file, command) {
  if (!existsSync(file)) return null;
  const read = parse(readFileSync(file, "utf8"), file, command);
  for (const [page, entry] of Object.entries(read.manifest))
    if (typeof entry?.hash !== "string" || !DATE.test(entry?.date ?? "") || !VERSION.test(entry?.since ?? ""))
      throw new Error(`${file}: ${page} needs a hash, a date (YYYY-MM-DD) and a version (since); run \`${command}\``);
  return read;
}

// As Prettier writes it, so formatting the repository leaves the file alone.
export function lastmodJson(manifest) {
  const lines = Object.keys(manifest)
    .sort()
    .map((page) => {
      const { hash, date, since } = manifest[page];
      return `  ${JSON.stringify(page)}: { "hash": ${JSON.stringify(hash)}, "date": ${JSON.stringify(date)}, "since": ${JSON.stringify(since)} }`;
    });
  return lines.length ? `{\n${lines.join(",\n")}\n}\n` : "{}\n";
}

export function writeLastmod(file, manifest) {
  writeFileSync(file, lastmodJson(manifest));
}

export function updateLastmod(manifest, hashes, dated) {
  const next = {};
  const changed = [];
  for (const [page, hash] of hashes) {
    const known = manifest?.[page];
    if (known?.hash === hash) next[page] = known;
    else {
      next[page] = { hash, ...dated(page) };
      changed.push(page);
    }
  }
  const removed = Object.keys(manifest ?? {}).filter((page) => !hashes.has(page));
  return { manifest: next, changed, removed };
}

export function lastmodProblems(read, hashes, file, command) {
  const problems = read.conflicted ? [`${file} has a merge conflict`] : [];
  for (const [page, hash] of hashes) {
    const known = read.manifest[page];
    if (!known) problems.push(`${page} is not in ${file}`);
    else if (known.hash !== hash) problems.push(`${page} changed since ${known.date}, the date ${file} gives it`);
  }
  for (const page of Object.keys(read.manifest)) if (!hashes.has(page)) problems.push(`${page} is in ${file}, but no longer a page`);
  return problems.length ? [...problems, `run \`${command}\` to date them`] : [];
}

// Between releases the repository has carried release candidates such as 0.7.5-rc.10, which come before 0.7.5 itself;
// release candidates never deployed the sites, so only their order against full releases matters.
const newer = (a, b) => {
  const [x, y] = [a, b].map((v) => v.split("-")[0].split(".").map(Number));
  for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return x[i] - y[i];
  return Number(!a.includes("-")) - Number(!b.includes("-"));
};

// The releases in CHANGELOG.md, which the Release workflow writes with each release's date: the build can read when a
// release went out without git.
export function releasesOf(changelog) {
  return [...changelog.matchAll(/^## \[(\d+\.\d+\.\d+)\] - (\d{4}-\d{2}-\d{2})$/gm)].map((m) => ({ version: m[1], date: m[2] }));
}

export const readReleases = (file) => (existsSync(file) ? releasesOf(readFileSync(file, "utf8")) : []);

// The sites go live only with a release: a page dated while `since` was current changed after that release, so readers
// and crawlers see the change from the next release on. A date before it would tell a crawler that saw the old page
// after that date that nothing changed. Until that release exists, the page keeps the date it was dated.
export function liveDate(entry, releases) {
  const next = releases.filter((r) => newer(r.version, entry.since) > 0).sort((a, b) => newer(a.version, b.version))[0];
  return next && next.date > entry.date ? next.date : entry.date;
}

const git = (cwd, args) => execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();

// Seeding a manifest once: the last commit that touched any of a page's files, and the version the repository had then.
export function gitSeed(files, cwd) {
  if (!files.length) return null;
  try {
    const [commit, date] = git(cwd, ["log", "-1", "--format=%H %cs", "--", ...files]).split(" ");
    if (!commit || !date) return null;
    const top = git(cwd, ["rev-parse", "--show-toplevel"]);
    const since = JSON.parse(git(top, ["show", `${commit}:package.json`])).version;
    return { date, since };
  } catch {
    return null;
  }
}
