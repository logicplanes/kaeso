import { existsSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";

const UI = "@logicplanes/kaeso-ui";
const TASO = "@logicplanes/taso";

const exported = (code: string) =>
  [...code.matchAll(/export \{([^}]*)\}/g)].flatMap((m) =>
    (m[1] ?? "")
      .split(",")
      .map(
        (part) =>
          part
            .trim()
            .split(/\s+as\s+/)
            .pop() ?? "",
      )
      .filter(Boolean),
  );

const scripts = (dir: string) => (existsSync(dir) ? readdirSync(dir).filter((f) => f.endsWith(".js")) : []);

/** Which of the library's own entries exports each name, so an import of the whole library becomes one of its part. */
export function uiEntries(dist: string): Map<string, string> {
  const entries = new Map<string, string>();
  const scan = (file: string, from: string) => {
    for (const name of exported(readFileSync(join(dist, file), "utf8"))) if (!entries.has(name)) entries.set(name, from);
  };
  scan("theme.js", `${UI}/theme`);
  scan("utils.js", `${UI}/utils`);
  for (const f of scripts(join(dist, "components/kaeso"))) scan(`components/kaeso/${f}`, `${UI}/kaeso/${f.slice(0, -3)}`);
  for (const f of scripts(join(dist, "components"))) scan(`components/${f}`, `${UI}/${f.slice(0, -3)}`);
  return entries;
}

/** The library's entries a source file imports values from, at once or later. */
export function uiImports(code: string, entries: Map<string, string>): string[] {
  const later = [...code.matchAll(/\bimport\(\s*["'](@logicplanes\/kaeso-ui(?:\/[\w/-]+)?)["']/g)].map(([, from = UI]) => from);
  const atOnce = [...code.matchAll(/import\s+(?!type\b)([^;"']*?)\s*from\s*["'](@logicplanes\/kaeso-ui(?:\/[\w/-]+)?)["']/g)].flatMap(
    ([, what = "", from = UI]) => {
      if (from !== UI) return [from];
      return what
        .replace(/[{}]/g, "")
        .split(",")
        .map((name) => name.trim())
        .filter((name) => name && !name.startsWith("type ") && name !== "icons")
        .map((name) => entries.get(name.split(/\s+as\s+/)[0] ?? name) ?? UI);
    },
  );
  return [...atOnce, ...later];
}

/** Taso's `dist`, as the library finds it. */
function tasoDist(dist: string): string | undefined {
  const at = join(dist, "../node_modules", TASO, "dist");
  return existsSync(at) ? realpathSync(at) : undefined;
}

const parts = (list = "") =>
  list
    .split(",")
    .map((part) => part.trim().split(/\s+as\s+/))
    .filter(([name]) => name);

/** The file each name comes from that an entry only passes on. */
function passedOn(code: string): Map<string, string> {
  const local = new Map<string, string>();
  for (const [, list, from = ""] of code.matchAll(/import\s*\{([^}]*)\}\s*from\s*["'](\.[^"']+)["']/g))
    for (const [name = "", as = name] of parts(list)) local.set(as, from);
  const given = new Map<string, string>();
  for (const [, list, from] of code.matchAll(/export\s*\{([^}]*)\}(?:\s*from\s*["'](\.[^"']+)["'])?/g))
    for (const [name = "", as = name] of parts(list)) {
      const file = from ?? local.get(name);
      if (file) given.set(as, file);
    }
  return given;
}

/** The library's scripts and Taso's, as paths from the library's `dist`, that none of these entries leads to, whether at once or later. */
export function unusedUiParts(dist: string, used: Iterable<string>): string[] {
  const taso = tasoDist(dist);
  const entryFile = (entry: string) => {
    const [library, at = dist] = entry === TASO || entry.startsWith(`${TASO}/`) ? [TASO, taso] : [UI, dist];
    const name = entry === library ? "index" : entry.slice(library.length + 1);
    const file = [`${name}.js`, `components/${name}.js`].map((f) => join(at, f)).find((f) => existsSync(f));
    if (!file) throw new Error(`ui-parts: ${entry} is no entry of ${at}`);
    return file;
  };
  const reached = new Set<string>();
  const follow = (file: string) => {
    if (reached.has(file)) return;
    reached.add(file);
    const code = readFileSync(file, "utf8");
    for (const [, next = ""] of code.matchAll(/(?:from|import)\s*\(?\s*["'`](\.[^"'`]+\.js)["'`]/g)) follow(resolve(dirname(file), next));
    // Some of Taso's entries pass on many parts, so what counts is the names taken from them.
    for (const [, list, entry = ""] of code.matchAll(/(?:\{([^}]*)\}\s*from|from|import)\s*\(?\s*["'`](@logicplanes\/taso(?:\/[\w/-]+)?)["'`]/g)) {
      const at = entryFile(entry);
      if (list === undefined) follow(at);
      else {
        const given = passedOn(readFileSync(at, "utf8"));
        for (const [name = ""] of parts(list)) follow(resolve(dirname(at), given.get(name) ?? at));
      }
    }
  };
  for (const entry of used) follow(entryFile(entry));
  return [dist, ...(taso ? [taso] : [])]
    .flatMap((at) => ["chunks", "components", "components/kaeso", "components/charts", "components/dashboard"].map((dir) => join(at, dir)))
    .flatMap((dir) => scripts(dir).map((f) => join(dir, f)))
    .filter((file) => !reached.has(file))
    .map((file) => relative(dist, file));
}
