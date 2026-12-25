import { readFileSync, readdirSync } from "node:fs";
import { join, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { catalogPlan, TRANSLATED } from "./i18n.mjs";

const root = join(fileURLToPath(import.meta.url), "../..");
const LOCALES = join(root, "src/i18n/locales");
const PREFIX = "virtual:kaeso-catalog/";
export const REPORT = ".vite/catalogs.json";

const translations = (locale) =>
  Object.assign({}, ...readdirSync(join(LOCALES, locale)).map((f) => JSON.parse(readFileSync(join(LOCALES, locale, f), "utf8"))));

const ESCAPES = {
  "<": "\\u003C",
  ">": "\\u003E",
  "\b": "\\b",
  "\f": "\\f",
  "\n": "\\n",
  "\r": "\\r",
  "\t": "\\t",
  "\0": "\\u0000",
  "\u2028": "\\u2028",
  "\u2029": "\\u2029",
};

// Every value written into a catalog module goes through here: these characters occur only inside JSON's strings, so their
// escapes keep the value while no value can close a <script> or end a line of code (CodeQL js/bad-code-sanitization).
const literal = (value) => JSON.stringify(value).replace(/[<>\b\f\n\r\t\0\u2028\u2029]/g, (c) => ESCAPES[c] ?? c);

const pick = (all, keys) => Object.fromEntries(keys.filter((k) => typeof all[k] === "string").map((k) => [k, all[k]]));

// Routes whose texts are the same share one catalog.
function catalogsOf(plan) {
  const ids = new Map();
  const texts = [];
  const routes = [...plan.routes].map(([route, { file, texts: keys }]) => {
    const key = keys.join("\n");
    if (!ids.has(key)) {
      ids.set(key, texts.length);
      texts.push(keys);
    }
    return { route, file, catalog: ids.get(key) };
  });
  return { routes, texts };
}

// What `import("virtual:kaeso-catalog/<locale>")` gives a translated language: its shell texts, and loaders for the
// gateway's errors, for the frame's late windows and for each route's.
export function catalogModules(plan = catalogPlan(), read = translations) {
  const { routes, texts } = catalogsOf(plan);
  const modules = new Map();
  for (const locale of TRANSLATED) {
    const all = read(locale);
    texts.forEach((keys, i) => modules.set(`${locale}-${i}`, `export default ${literal(pick(all, keys))};`));
    const loaders = routes.map(({ route, catalog }) => `${literal(route)}: () => import(${literal(`${PREFIX}${locale}-${catalog}`)})`);
    modules.set(`${locale}-errors`, `export default ${literal(pick(all, plan.errors))};`);
    modules.set(`${locale}-late`, `export default ${literal(pick(all, plan.late))};`);
    const late = `() => import(${literal(`${PREFIX}${locale}-late`)})`;
    const errors = `() => import(${literal(`${PREFIX}${locale}-errors`)})`;
    modules.set(
      locale,
      `export const shell = ${literal(pick(all, plan.shell))};\nexport const errors = ${errors};\nexport const late = ${late};\nexport const routes = {${loaders.join(", ")}};`,
    );
  }
  return modules;
}

// The console's catalogs, cut into the texts every page loads first, the gateway's errors, the frame's late windows, and the texts of each route,
// which load with it.
export function catalogs() {
  let built;
  const get = () => {
    if (!built) {
      const plan = catalogPlan();
      if (plan.problems.length) throw new Error(`kaeso-catalogs: ${plan.problems.join("; ")}`);
      built = { plan, modules: catalogModules(plan) };
    }
    return built;
  };
  return {
    name: "kaeso-catalogs",
    buildStart() {
      get();
    },
    resolveId: (id) => (id.startsWith(PREFIX) ? `\0${id}` : undefined),
    load(id) {
      if (!id.startsWith(`\0${PREFIX}`)) return undefined;
      const code = get().modules.get(id.slice(PREFIX.length + 1));
      if (code === undefined) throw new Error(`kaeso-catalogs: no catalog ${id.slice(1)}`);
      return code;
    },
    handleHotUpdate({ file, server }) {
      if (!file.startsWith(join(root, "src") + sep)) return;
      built = undefined;
      for (const module of server.moduleGraph.idToModuleMap.values()) if (module.id?.startsWith(`\0${PREFIX}`)) server.moduleGraph.invalidateModule(module);
    },
    generateBundle(_options, bundle) {
      const files = new Map(
        Object.values(bundle)
          .filter((c) => c.type === "chunk" && c.facadeModuleId?.startsWith(`\0${PREFIX}`))
          .map((c) => [c.facadeModuleId.slice(PREFIX.length + 1), c.fileName]),
      );
      const { routes } = catalogsOf(get().plan);
      const report = Object.fromEntries(
        TRANSLATED.map((locale) => [
          locale,
          { shell: files.get(locale), routes: Object.fromEntries(routes.map(({ file, catalog }) => [file, files.get(`${locale}-${catalog}`)])) },
        ]),
      );
      this.emitFile({ type: "asset", fileName: REPORT, source: `${JSON.stringify(report, null, 2)}\n` });
    },
  };
}
