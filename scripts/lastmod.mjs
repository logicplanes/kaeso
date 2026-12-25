// The date each page of a site last changed, for its sitemap's <lastmod>. The sites go live only with a release, and are
// built from a shallow clone of its tag, without history. So the Release workflow dates the pages, in a manifest it
// commits: page → hash of its content, and the day of the release that brought this content. Nothing else writes it.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

export const contentHash = (text) => createHash("sha256").update(text).digest("base64url").slice(0, 22);

export const today = (now = new Date()) => now.toISOString().slice(0, 10);

const isDate = (text) => /^\d{4}-\d{2}-\d{2}$/.test(text) && new Date(text).toJSON()?.slice(0, 10) === text;

export function readLastmod(file) {
  if (!existsSync(file)) return null;
  let manifest;
  try {
    manifest = JSON.parse(readFileSync(file, "utf8"));
  } catch {
    throw new Error(`${file} is not JSON; only a release writes it, so take it from the branch you merge into`);
  }
  // Nothing but the two: an entry of the time when pull requests dated their pages also has a version, and its date is not a
  // release's.
  for (const [page, entry] of Object.entries(manifest))
    if (typeof entry?.hash !== "string" || !isDate(entry.date ?? "") || Object.keys(entry).length !== 2)
      throw new Error(
        `${file}: ${page} needs a hash and a date (YYYY-MM-DD) and nothing else; only a release writes it, so take it from the branch you merge into`,
      );
  return manifest;
}

// As Prettier writes it, so formatting the repository leaves the file alone.
export function lastmodJson(manifest) {
  const lines = Object.keys(manifest)
    .sort()
    .map((page) => `  ${JSON.stringify(page)}: { "hash": ${JSON.stringify(manifest[page].hash)}, "date": ${JSON.stringify(manifest[page].date)} }`);
  return lines.length ? `{\n${lines.join(",\n")}\n}\n` : "{}\n";
}

export function writeLastmod(file, manifest) {
  writeFileSync(file, lastmodJson(manifest));
}

// What the manifest says once every page whose content it doesn't know is dated `day`: a release's own day when the
// release writes it, and today in any other build, whose changes no release has yet.
export function dateLastmod(manifest, hashes, day) {
  const dated = {};
  const changed = [];
  for (const [page, hash] of hashes) {
    if (manifest?.[page]?.hash === hash) dated[page] = manifest[page];
    else {
      dated[page] = { hash, date: day };
      changed.push(page);
    }
  }
  const removed = Object.keys(manifest ?? {}).filter((page) => !hashes.has(page));
  return { manifest: dated, changed, removed };
}

export const datesOf = (manifest) => Object.fromEntries(Object.entries(manifest).map(([page, { date }]) => [page, date]));

export function releaseDay(args, command) {
  if (args.length === 1 && isDate(args[0])) return args[0];
  throw new Error(`usage: ${command} <the release's date, YYYY-MM-DD>\nOnly the Release workflow runs it: a page you change needs no date from you.`);
}
