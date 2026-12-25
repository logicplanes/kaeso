import { existsSync, readFileSync, statSync } from "node:fs";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
// Another build can be checked too, such as one from before a fix.
const dist = process.env.KAESO_CONSOLE_DIST ?? join(root, "dist");

const TYPES: Record<string, string> = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".woff2": "font/woff2",
  ".webmanifest": "application/manifest+json",
};

/** A file of the build as the console's Caddy serves it: every other address is the console's page. */
export function file(path: string): { contentType: string; body: Buffer } {
  const asked = join(dist, path);
  const found = existsSync(asked) && statSync(asked).isFile() ? asked : join(dist, "index.html");
  return { contentType: TYPES[extname(found)] ?? "application/octet-stream", body: readFileSync(found) };
}

type Manifest = Record<string, { file: string; isDynamicEntry?: boolean }>;

if (!existsSync(join(dist, ".vite/manifest.json"))) throw new Error("There is no build of the console to load: run `pnpm --filter kaeso-console build` first.");
const manifest = JSON.parse(readFileSync(join(dist, ".vite/manifest.json"), "utf8")) as Manifest;

/** The files the console asks for on its own, once it runs. */
export const lazyFiles = new Set(
  Object.values(manifest)
    .filter((chunk) => chunk.isDynamicEntry)
    .map((chunk) => `/${chunk.file}`),
);

/** The frames the console shows while a page loads, each with the file its code is in. */
export const frames = ["src/router.tsx", "src/shell/route-pending.tsx"].flatMap((source) =>
  [...readFileSync(join(root, source), "utf8").matchAll(/lazyPending\(\(\) => import\("(\.[^"]+)"\)/g)].map(([, path = ""]) => {
    const key = `${join(source, "..", path)}.tsx`;
    const chunk = manifest[key];
    if (!chunk) throw new Error(`The build has no file for ${key}, which ${source} shows while a page loads.`);
    return { name: path.slice(path.lastIndexOf("/") + 1), file: `/${chunk.file}` };
  }),
);

/** The files of the translated languages: the texts every page needs, and each route's by its source file. */
export const catalogs = JSON.parse(readFileSync(join(dist, ".vite/catalogs.json"), "utf8")) as Record<
  "de" | "zh-CN",
  { shell: string; routes: Record<string, string> }
>;
