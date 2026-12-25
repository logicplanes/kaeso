import { readFileSync } from "node:fs";
import { join } from "node:path";
import { contentHash, dateLastmod, datesOf, readLastmod, today, writeLastmod } from "../../../scripts/lastmod.mjs";

const TAG = /<(?:[^>"']|"[^"]*"|'[^']*')*>/g;
const ENTITIES = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " " };
const decode = (s) =>
  s.replace(/&(#\d+|#x[\da-f]+|\w+);/gi, (whole, name) => {
    if (name[0] !== "#") return ENTITIES[name.toLowerCase()] ?? whole;
    return String.fromCodePoint(name[1] === "x" || name[1] === "X" ? parseInt(name.slice(2), 16) : Number(name.slice(1)));
  });
// One pass can join the halves of a tag it removed into a new one (`<scr<script></script>ipt>`), so it repeats until
// nothing changes.
const untilStable = (text, pattern) => {
  for (let before = ""; before !== text;) [before, text] = [text, text.replace(pattern, "")];
  return text;
};
const escapeRegExp = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

// A release writes its version into some pages, which is a new release rather than new content, and how a highlighter or
// React splits and escapes the text must not date a page: tags go without a trace and entities are read as characters.
export function pageText(html, version) {
  const main = /<main\b[^>]*>([\s\S]*)<\/main>/.exec(html)?.[1] ?? "";
  const text = decode(untilStable(untilStable(main, /<(script|style|template)\b[\s\S]*?<\/\1>/g), TAG))
    .replace(/\s+/g, " ")
    .trim();
  return version ? text.replace(new RegExp(`(?<![\\d.])${escapeRegExp(version)}(?![\\d.])`, "g"), "{{version}}") : text;
}

// `release` is the day of the release that writes the dates. Every other build only reads them, and says today for a page
// that changed since.
export function datePages({ root, addresses, htmlOf, version, release, now = new Date() }) {
  const file = join(root, "lastmod.json");
  const known = readLastmod(file);
  if (!known) return {};
  const hashes = new Map(addresses.map((address) => [address, contentHash(pageText(htmlOf(address), version))]));
  const { manifest } = dateLastmod(known, hashes, release ?? today(now));
  if (release) writeLastmod(file, manifest);
  return datesOf(manifest);
}

export const packageVersion = (root) => JSON.parse(readFileSync(join(root, "../../package.json"), "utf8")).version;
