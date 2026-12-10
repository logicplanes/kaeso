// The date each page of a site last changed, for its sitemap's <lastmod>. The production build runs from a shallow
// clone of a release tag, without history, so the dates live in a committed manifest: page → hash of its content and
// the day that hash last changed. `pnpm lastmod` updates it; the site's checks fail when a page no longer matches it.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

export const contentHash = (text) => createHash("sha256").update(text).digest("base64url").slice(0, 22);

export const today = (now = new Date()) => now.toISOString().slice(0, 10);

export function readLastmod(file, command) {
  if (!existsSync(file)) return null;
  const manifest = JSON.parse(readFileSync(file, "utf8"));
  for (const [page, entry] of Object.entries(manifest))
    if (typeof entry?.hash !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(entry?.date ?? ""))
      throw new Error(`${file}: ${page} needs a hash and a date (YYYY-MM-DD); run \`${command}\``);
  return manifest;
}

// One page a line, in address order and as Prettier writes it, so pull requests that date different pages merge.
export function lastmodJson(manifest) {
  const lines = Object.keys(manifest)
    .sort()
    .map((page) => `  ${JSON.stringify(page)}: { "hash": ${JSON.stringify(manifest[page].hash)}, "date": ${JSON.stringify(manifest[page].date)} }`);
  return lines.length ? `{\n${lines.join(",\n")}\n}\n` : "{}\n";
}

export function writeLastmod(file, manifest) {
  writeFileSync(file, lastmodJson(manifest));
}

// A page keeps its date while its hash stays; a new or changed page gets dateOf(page); a page that is gone leaves.
export function updateLastmod(manifest, hashes, dateOf) {
  const next = {};
  const changed = [];
  for (const [page, hash] of hashes) {
    const known = manifest?.[page];
    if (known?.hash === hash) next[page] = known;
    else {
      next[page] = { hash, date: dateOf(page) };
      changed.push(page);
    }
  }
  const removed = Object.keys(manifest ?? {}).filter((page) => !hashes.has(page));
  return { manifest: next, changed, removed };
}

export function lastmodProblems(manifest, hashes, file, command) {
  const problems = [];
  for (const [page, hash] of hashes) {
    const known = manifest[page];
    if (!known) problems.push(`${page} is not in ${file}`);
    else if (known.hash !== hash) problems.push(`${page} changed since ${known.date}, the date ${file} gives it`);
  }
  for (const page of Object.keys(manifest)) if (!hashes.has(page)) problems.push(`${page} is in ${file}, but no longer a page`);
  return problems.length ? [...problems, `run \`${command}\` to date them`] : [];
}

// Seeding a manifest once: the last commit that touched any of a page's files, or null when none did.
export function gitDate(files, cwd) {
  if (!files.length) return null;
  try {
    const date = execFileSync("git", ["log", "-1", "--format=%cs", "--", ...files], { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
    return date || null;
  } catch {
    return null;
  }
}
