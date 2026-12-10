import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { gitSeed, readLastmod, today, updateLastmod, writeLastmod } from "../../../../scripts/lastmod.mjs";
import { LOCALES } from "../../src/i18n/locales.ts";
import { buildDocs, kaesoVersion, lastmodCommand, lastmodFileOf, pageHashes } from "./docs.ts";

export interface LastmodRun {
  file: string;
  changed: string[];
  removed: string[];
}

// `seed` reads history, which the release tag's shallow clone has none of: it is for filling a manifest once.
export function updateDocsLastmod(root: string, dir: string, version: string, { seed = false, now = new Date() } = {}): LastmodRun {
  const contentDir = join(root, dir);
  const docs = buildDocs(contentDir, root, version, undefined, { dated: false });
  const file = lastmodFileOf(contentDir);
  const dated = { date: today(now), since: version };
  const seeded = seed ? new Map(LOCALES.flatMap((l) => docs.sites[l].pages.map((page) => [page.path, gitSeed([page.file], root) ?? dated] as const))) : null;
  const result = updateLastmod(
    seed ? null : (readLastmod(file, lastmodCommand(dir))?.manifest ?? null),
    pageHashes(docs.sites),
    (page) => seeded?.get(page) ?? dated,
  );
  writeLastmod(file, result.manifest);
  return { file: relative(root, file), changed: result.changed, removed: result.removed };
}

export function lastmodCli(root: string, argv: readonly string[], content = "content"): string {
  const run = updateDocsLastmod(root, content, kaesoVersion(root), { seed: argv.includes("--seed") });
  return `lastmod: ${run.changed.length} pages dated, ${run.removed.length} removed, in ${run.file}`;
}

if (import.meta.main) console.log(lastmodCli(join(dirname(fileURLToPath(import.meta.url)), "../.."), process.argv, process.env.KAESO_DOCS_CONTENT));
