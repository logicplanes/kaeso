// `pnpm --filter kaeso-showcase lastmod [--seed]`: builds the site, which then dates its pages instead of checking them.
import { fileURLToPath } from "node:url";
import { build } from "astro";

process.env.KAESO_LASTMOD = process.argv.includes("--seed") ? "seed" : "write";
await build({ root: fileURLToPath(new URL("..", import.meta.url)) });
