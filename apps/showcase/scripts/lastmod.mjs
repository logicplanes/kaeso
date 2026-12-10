import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { contentHash, gitSeed, lastmodProblems, liveDate, readLastmod, readReleases, today, updateLastmod, writeLastmod } from "../../../scripts/lastmod.mjs";
import { inLanguage, languageOf } from "../../../scripts/check-site.mjs";

export const LASTMOD_COMMAND = "pnpm --filter kaeso-showcase lastmod";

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

export function sourcesOf(address, root) {
  const language = languageOf(address);
  const within = inLanguage(address, "en");
  const component = /^\/components\/([\w-]+)$/.exec(within)?.[1];
  const page = within === "/" ? "index" : within.slice(1);
  const files = component
    ? [`src/demos/${component}.tsx`, `../../packages/ui/src/components/${component}`]
    : [
        `src/pages/[...lang]/${page}.astro`,
        `src/guides/${page}/${language}.md`,
        `src/guides/${page}/${language}.mdx`,
        ...(page === "for-agents" && language === "en" ? ["../../packages/ui/AGENTS.md"] : []),
        ...(page === "index" ? ["src/components/ComponentGrid.tsx"] : []),
      ];
  return files.filter((file) => existsSync(join(root, file)));
}

export function datePages({ root, addresses, htmlOf, version, mode = "check", now = new Date() }) {
  const file = join(root, "lastmod.json");
  const hashes = new Map(addresses.map((address) => [address, contentHash(pageText(htmlOf(address), version))]));
  const releases = readReleases(join(root, "../../CHANGELOG.md"));
  const live = (manifest) => Object.fromEntries(Object.entries(manifest).map(([page, entry]) => [page, liveDate(entry, releases)]));
  const read = readLastmod(file, LASTMOD_COMMAND);
  if (mode === "check") {
    if (!read) return { dates: {}, problems: [`lastmod.json is missing; run \`${LASTMOD_COMMAND}\``] };
    return { dates: live(read.manifest), problems: lastmodProblems(read, hashes, "lastmod.json", LASTMOD_COMMAND) };
  }
  const dated = { date: today(now), since: version };
  const { manifest } = updateLastmod(mode === "seed" ? null : (read?.manifest ?? null), hashes, (address) =>
    mode === "seed" ? (gitSeed(sourcesOf(address, root), root) ?? dated) : dated,
  );
  writeLastmod(file, manifest);
  return { dates: live(manifest), problems: [] };
}

export const packageVersion = (root) => JSON.parse(readFileSync(join(root, "../../package.json"), "utf8")).version;
