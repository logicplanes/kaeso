import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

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

const weights = new Map<string, number>();
/** What a file weighs on its way, in bytes. */
export function packed(path: string): number {
  const known = weights.get(path) ?? gzipSync(file(path).body, { level: 9 }).length;
  weights.set(path, known);
  return known;
}

type Manifest = Record<string, { file: string; isDynamicEntry?: boolean; imports?: string[] }>;

if (!existsSync(join(dist, ".vite/manifest.json"))) throw new Error("There is no build of the console to load: run `pnpm --filter kaeso-console build` first.");
const manifest = JSON.parse(readFileSync(join(dist, ".vite/manifest.json"), "utf8")) as Manifest;

/** The files the console asks for on its own, once it runs. */
export const lazyFiles = new Set(
  Object.values(manifest)
    .filter((chunk) => chunk.isDynamicEntry)
    .map((chunk) => `/${chunk.file}`),
);

/** The names of the pages' files, which every page but the sign-in waits for (see pageFiles() in vite.config.ts). */
export const pageFiles = `/assets/${readdirSync(join(dist, "assets")).find((name) => /^page-files-.*\.js$/.test(name))}`;
lazyFiles.add(pageFiles);

/** The frames the console shows while a page loads, each with the file its code is in. */
export const frames = ["src/shell/route-pending-load.ts"].flatMap((source) =>
  [...readFileSync(join(root, source), "utf8").matchAll(/lazyPending\(\(\) => import\("(\.[^"]+)"\)/g)].map(([, path = ""]) => {
    const key = `${join(source, "..", path)}.tsx`;
    const chunk = manifest[key];
    if (!chunk) throw new Error(`The build has no file for ${key}, which ${source} shows while a page loads.`);
    return { name: path.slice(path.lastIndexOf("/") + 1), file: `/${chunk.file}` };
  }),
);

function withImports(key: string, seen = new Set<string>()): Set<string> {
  if (seen.has(key)) return seen;
  seen.add(key);
  for (const each of manifest[key]?.imports ?? []) withImports(each, seen);
  return seen;
}

/** Every file that leads someone who is signed out from one of the console's pages to the sign-in. */
export const toSignIn = new Set(
  Object.keys(manifest)
    .filter((key) => key === "index.html" || /^src\/routes\/(_app|sign-in)\.tsx/.test(key))
    .flatMap((key) => [...withImports(key)])
    .map((key) => `/${manifest[key]?.file}`),
);

/** The file of the console's own frame, which every page inside waits for, and one it imports that isn't there from the start. */
export const shell = (() => {
  const key = "src/routes/_app.tsx?tsr-split=component";
  const first = withImports("index.html");
  const own = manifest[key];
  const imported = manifest[[...withImports(key)].find((each) => each !== key && !first.has(each)) ?? ""];
  if (!own || !imported) throw new Error(`The build has no file for ${key}, or none that it alone imports.`);
  return { own: `/${own.file}`, imported: `/${imported.file}` };
})();

/** The file of the page at an address of the console. */
export function pageOf(path: string): string {
  const route = path.replace(/^\/orgs\/[^/]+/, "orgs/$org").replace(/\/projects\/[^/]+/, "/projects/$project");
  const chunk = [route, `${route}/index`].map((name) => manifest[`src/routes/_app/${name}.tsx?tsr-split=component`]).find(Boolean);
  if (!chunk) throw new Error(`The build has no file for the page at ${path}.`);
  return `/${chunk.file}`;
}

/** Parts whose code comes after their page's, by the name of their file. */
export const late = Object.fromEntries(
  [
    "src/features/org-home/release-banner.tsx",
    "src/shell/listeners.tsx",
    "src/shell/palette-ui.tsx",
    "src/shell/late-windows.ts",
    "src/shell/phone-search.tsx",
    "src/kaeso/allowed-networks.tsx",
    "src/kaeso/today/first-example.tsx",
    "src/api/queries/route-prefetch.ts",
    "../../packages/ui/dist/components/toast.js",
  ].map((key) => {
    const chunk = manifest[key];
    if (!chunk) throw new Error(`The build has no file of its own for ${key}.`);
    return [key.slice(key.lastIndexOf("/") + 1, key.lastIndexOf(".")), `/${chunk.file}`];
  }),
) as Record<
  "release-banner" | "listeners" | "palette-ui" | "late-windows" | "phone-search" | "allowed-networks" | "first-example" | "route-prefetch" | "toast",
  string
>;

/** The files of the translated languages: the texts every page needs, and each route's by its source file. */
export const catalogs = JSON.parse(readFileSync(join(dist, ".vite/catalogs.json"), "utf8")) as Record<
  "de" | "zh-CN",
  { shell: string; routes: Record<string, string> }
>;
