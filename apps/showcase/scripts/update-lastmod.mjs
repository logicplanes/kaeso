// `pnpm --filter kaeso-showcase lastmod <the release's date>`, which only the Release workflow runs: builds the site,
// which then writes the pages' dates into lastmod.json.
import { fileURLToPath } from "node:url";
import { build } from "astro";
import { releaseDay } from "../../../scripts/lastmod.mjs";

process.env.KAESO_LASTMOD = releaseDay(process.argv.slice(2), "pnpm --filter kaeso-showcase lastmod");
await build({ root: fileURLToPath(new URL("..", import.meta.url)) });
