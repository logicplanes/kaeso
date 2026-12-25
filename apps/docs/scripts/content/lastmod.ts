import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { dateLastmod, readLastmod, releaseDay, writeLastmod } from "../../../../scripts/lastmod.mjs";
import { buildDocs, kaesoVersion, lastmodFileOf, pageHashes } from "./docs.ts";

// `lastmod <the release's date>`, which only the Release workflow runs.
export function lastmodCli(root: string, args: readonly string[], content = "content"): string {
  const day = releaseDay(args, "pnpm --filter kaeso-docs lastmod");
  const contentDir = join(root, content);
  const file = lastmodFileOf(contentDir);
  const { manifest, changed, removed } = dateLastmod(readLastmod(file), pageHashes(buildDocs(contentDir, root, kaesoVersion(root)).sites), day);
  writeLastmod(file, manifest);
  return `lastmod: ${changed.length} pages dated ${day}, ${removed.length} removed, in ${relative(root, file)}`;
}

if (import.meta.main) console.log(lastmodCli(join(dirname(fileURLToPath(import.meta.url)), "../.."), process.argv.slice(2)));
