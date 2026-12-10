import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { contentHash, gitDate, lastmodProblems, readLastmod, today, updateLastmod, writeLastmod } from "../../../scripts/lastmod.mjs";
import { inLanguage } from "../../../scripts/check-site.mjs";

export const LASTMOD_COMMAND = "pnpm --filter kaeso-showcase lastmod";

const TAG = /<(?:[^>"']|"[^"]*"|'[^']*')*>/g;

// What a reader reads: the page's main text. A release writes its version into some pages, which is a new release, not
// new content, and a page's markup and the sidebar every page shares change no page's date.
export function pageText(html, version) {
  const main = /<main\b[^>]*>([\s\S]*)<\/main>/.exec(html)?.[1] ?? "";
  const text = main
    .replace(/<(script|style|template)\b[\s\S]*?<\/\1>/g, " ")
    .replace(TAG, " ")
    .replace(/\s+/g, " ")
    .trim();
  return version ? text.split(version).join("{{version}}") : text;
}

// The files a page is made from, for dating it from history once: its page, and a component's demo and source.
export function sourcesOf(address, root) {
  const within = inLanguage(address, "en");
  const component = /^\/components\/([\w-]+)$/.exec(within)?.[1];
  const files = component
    ? [`src/demos/${component}.tsx`, `../../packages/ui/src/components/${component}`]
    : [`src/pages/[...lang]${within === "/" ? "/index" : within}.astro`, ...(within === "/" ? ["src/components/ComponentGrid.tsx"] : [])];
  return files.filter((file) => existsSync(join(root, file)));
}

// mode "check" fails on a page whose text no longer matches the manifest; "write" dates changed pages today; "seed"
// dates every page from history.
export function datePages({ root, addresses, htmlOf, version, mode = "check", now = new Date() }) {
  const file = join(root, "lastmod.json");
  const hashes = new Map(addresses.map((address) => [address, contentHash(pageText(htmlOf(address), version))]));
  if (mode === "check") {
    const manifest = readLastmod(file, LASTMOD_COMMAND);
    if (!manifest) return { manifest: {}, problems: [`lastmod.json is missing; run \`${LASTMOD_COMMAND}\``] };
    return { manifest, problems: lastmodProblems(manifest, hashes, "lastmod.json", LASTMOD_COMMAND) };
  }
  const day = today(now);
  const dateOf = (address) => (mode === "seed" ? gitDate(sourcesOf(address, root), root) : null) ?? day;
  const { manifest } = updateLastmod(mode === "seed" ? null : readLastmod(file, LASTMOD_COMMAND), hashes, dateOf);
  writeLastmod(file, manifest);
  return { manifest, problems: [] };
}

export const packageVersion = (root) => JSON.parse(readFileSync(join(root, "../../packages/ui/package.json"), "utf8")).version;
