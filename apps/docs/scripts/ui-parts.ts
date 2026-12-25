import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";

const UI = "@logicplanes/kaeso-ui";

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

/** The library's scripts, as paths in its `dist`, that none of these entries leads to, whether at once or later. */
export function unusedUiParts(dist: string, used: Iterable<string>): string[] {
  const reached = new Set<string>();
  const follow = (file: string) => {
    if (reached.has(file)) return;
    reached.add(file);
    for (const [, next = ""] of readFileSync(file, "utf8").matchAll(/(?:from|import)\s*\(?\s*["'`](\.[^"'`]+\.js)["'`]/g)) follow(resolve(dirname(file), next));
  };
  for (const entry of used) {
    const name = entry === UI ? "index" : entry.slice(UI.length + 1);
    const file = [`${name}.js`, `components/${name}.js`].map((f) => join(dist, f)).find((f) => existsSync(f));
    if (!file) throw new Error(`ui-parts: ${entry} is no entry of ${dist}`);
    follow(file);
  }
  return ["chunks", "components", "components/kaeso", "components/charts", "components/dashboard"]
    .flatMap((dir) => scripts(join(dist, dir)).map((f) => join(dist, dir, f)))
    .filter((file) => !reached.has(file))
    .map((file) => relative(dist, file));
}
