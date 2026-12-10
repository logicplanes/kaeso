import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { gitDate, readLastmod, today, updateLastmod, writeLastmod } from "../../../../scripts/lastmod.mjs";
import { LOCALES } from "../../src/i18n/locales.ts";
import { LASTMOD_COMMAND, buildDocs, kaesoVersion, lastmodFileOf, pageHashes } from "./docs.ts";

export interface LastmodRun {
  file: string;
  changed: string[];
  removed: string[];
}

// Dates every page whose Markdown changed since the manifest last saw it. With `seed`, every page is dated anew from
// the last commit that touched its file, which a checkout with history can do once.
export function updateDocsLastmod(root: string, dir: string, version: string, { seed = false, now = new Date() } = {}): LastmodRun {
  const contentDir = join(root, dir);
  const docs = buildDocs(contentDir, root, version);
  const file = lastmodFileOf(contentDir);
  const day = today(now);
  const seeded = seed ? new Map(LOCALES.flatMap((l) => docs.sites[l].pages.map((page) => [page.path, gitDate([page.file], root) ?? day] as const))) : null;
  const result = updateLastmod(seed ? null : readLastmod(file, LASTMOD_COMMAND), pageHashes(docs.sites), (page) => seeded?.get(page) ?? day);
  writeLastmod(file, result.manifest);
  return { file: relative(root, file), changed: result.changed, removed: result.removed };
}

export function lastmodCommand(root: string, argv: readonly string[], content = "content"): string {
  const run = updateDocsLastmod(root, content, kaesoVersion(root), { seed: argv.includes("--seed") });
  return `lastmod: ${run.changed.length} pages dated, ${run.removed.length} removed, in ${run.file}`;
}

if (import.meta.main) console.log(lastmodCommand(join(dirname(fileURLToPath(import.meta.url)), "../.."), process.argv, process.env.KAESO_DOCS_CONTENT));
