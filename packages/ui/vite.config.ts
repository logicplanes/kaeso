import { createHash } from "node:crypto";
import { readdirSync, existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { loadUiMessages } from "@logicplanes/taso/i18n";

const src = resolve(import.meta.dirname, "src");
const dirs = (dir: string) =>
  existsSync(dir)
    ? readdirSync(dir, { withFileTypes: true })
        .filter((d) => d.isDirectory() && !d.name.startsWith("_"))
        .map((d) => d.name)
    : [];

const entries: Record<string, string> = {
  index: resolve(src, "index.ts"),
  format: resolve(src, "format/index.ts"),
  theme: resolve(src, "theme/index.ts"),
  utils: resolve(src, "utils/index.ts"),
  i18n: resolve(src, "i18n/index.tsx"),
  "i18n-provider": resolve(src, "i18n/provider.tsx"),
  drawings: resolve(src, "icons/drawings.ts"),
};
// Each icon is an entry of its own, so a component's file brings only the icons it draws.
for (const file of readdirSync(resolve(src, "icons/drawings"))) entries[`icons/${file.replace(/\.ts$/, "")}`] = resolve(src, "icons/drawings", file);
for (const name of dirs(resolve(src, "components"))) {
  if (existsSync(resolve(src, "components", name, "index.ts"))) entries[`components/${name}`] = resolve(src, "components", name, "index.ts");
}
for (const file of [
  "identity",
  "moments",
  "usage",
  "rights",
  "source-badge",
  "grant-summary",
  "effective-access",
  "provider-picker",
  "role-picker",
  "client-logo",
]) {
  entries[`components/kaeso/${file}`] = resolve(src, "components/kaeso", `${file}.tsx`);
}
entries["components/kaeso/brands"] = resolve(src, "components/kaeso/brands.ts");
for (const file of ["timeseries", "bar", "sparkline", "donut", "share-bar", "heatmap", "sankey", "swatches"]) {
  entries[`components/charts/${file}`] = resolve(src, "components/charts", file === "share-bar" ? "share-bar.tsx" : `${file}.ts`);
}
// A page with a dialog that loads when it opens needs the scope around it, and not the dialog.
entries["components/dialog-scope"] = resolve(src, "components/dialog/scope.ts");
// Sign-in needs its layout and none of the sections beside it.
entries["components/auth-layout"] = resolve(src, "components/section/auth-layout.tsx");
// The dashboard's parts are entries of their own, so a page loads only the parts it shows.
for (const file of ["metric-tabs", "rank-list", "legend", "model-card", "about-header"]) {
  entries[`components/dashboard/${file}`] = resolve(src, "components/dashboard", `${file}.tsx`);
}

// Pages with a model to choose need only the picker, not the Playground around it, and an empty Playground no replies, whose
// Markdown weighs more than all the rest of it.
for (const file of [
  "model-picker",
  "model-groups",
  "composer",
  "compare-grid",
  "parameter-panel",
  "question-editor",
  "decision-questions",
  "response-view",
  "response-metrics",
  "media-response",
  "decision-response",
]) {
  entries[`components/playground/${file}`] = resolve(src, "components/playground", `${file}.tsx`);
}

const pkg = JSON.parse(readFileSync(resolve(import.meta.dirname, "package.json"), "utf8")) as {
  dependencies?: Record<string, string>;
  peerDependencies?: Record<string, string>;
};
const external = [...Object.keys(pkg.dependencies ?? {}), ...Object.keys(pkg.peerDependencies ?? {})].map(
  (name) => new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\/]/g, "\\$&")}(\\/|$)`),
);

function stripVariantDescriptions() {
  return {
    name: "kaeso-strip-variant-descriptions",
    enforce: "pre" as const,
    transform(code: string, id: string) {
      if (!id.includes("/src/components/")) return null;
      if (!code.includes("_VARIANTS")) return null;
      const out = code.replace(
        /(export const KAESO_\w+_VARIANTS = \{)([\s\S]*?)(\n\} as const;)/g,
        (_m, head: string, body: string, tail: string) => head + body.replace(/,\s*description:\s*(?:"(?:[^"\\]|\\.)*"|`(?:[^`\\]|\\.)*`)/g, "") + tail,
      );
      return out === code ? null : { code: out, map: null };
    },
  };
}

function directIcons() {
  const vocabulary = readFileSync(resolve(src, "icons/vocabulary.ts"), "utf8");
  const body = vocabulary.slice(vocabulary.indexOf("export const icons"));
  const meaning = new Map([...body.matchAll(/^\s+(\w+): (\w+),/gm)].map((m) => [m[1]!, m[2]!]));
  return {
    name: "kaeso-direct-icons",
    enforce: "pre" as const,
    transform(code: string, id: string) {
      if (!id.includes("/src/components/")) return null;
      if (!/import \{ icons \} from "\.\.\/\.\.\/icons\/vocabulary\.js";/.test(code)) return null;
      const used = new Set<string>();
      let out = code.replace(/\bicons\.(\w+)\b/g, (whole, name: string) => {
        const icon = meaning.get(name);
        if (!icon) throw new Error(`${id}: icons.${name} is not in the vocabulary`);
        used.add(icon);
        return `__icon_${icon}`;
      });
      out = out.replace(/import \{ icons \} from "\.\.\/\.\.\/icons\/vocabulary\.js";/, () =>
        [...used]
          .map((i) => {
            const file = i.replace(/([a-z0-9])([A-Z])/g, "$1-$2").toLowerCase();
            const own = existsSync(resolve(src, `icons/drawings/${file}.ts`));
            return `import { ${i} as __icon_${i} } from "${own ? `../../icons/drawings/${file}.js` : `@logicplanes/taso/icons/${file}`}";`;
          })
          .join("\n"),
      );
      return { code: out, map: null };
    },
  };
}

// The apps' builds look a name up in the file that gives it out, and a server component can't take `export *` from a file
// for the browser, so what the library passes on from Taso is written out by name.
function passedOnByName(): Plugin {
  return {
    name: "kaeso-passed-on-by-name",
    enforce: "pre",
    async transform(code, id) {
      if (!/\/src\/.*\.tsx?$/.test(id) || !code.includes('export * from "@logicplanes/taso')) return null;
      const own = new Set(
        [...code.matchAll(/^export \{([^}]*)\}/gm)]
          .flatMap((m) => m[1]!.split(","))
          .map((part) =>
            part
              .trim()
              .split(/\s+as\s+/)
              .pop()!,
          )
          .concat([...code.matchAll(/^export (?:async )?(?:const|function|class) (\w+)/gm)].map((m) => m[1]!)),
      );
      let out = code;
      for (const [line, from] of code.matchAll(/^export \* from "(@logicplanes\/taso[^"]*)";$/gm)) {
        const names = Object.keys((await import(from!)) as object).filter((name) => name !== "default" && !own.has(name));
        out = out.replace(line, `export { ${names.join(", ")} } from "${from}";`);
      }
      return { code: out, map: null };
    },
  };
}

// Taso's words go into the library's file of each language. As a second file they'd cost every German or Chinese page 0.7 kB and a request.
function wordsInOneFile(): Plugin {
  return {
    name: "kaeso-words-in-one-file",
    enforce: "pre",
    async transform(code, id) {
      const locale = /[\\/]src[\\/]i18n[\\/]locales[\\/](de|zh-CN)\.ts$/.exec(id)?.[1];
      if (!locale && !/[\\/]src[\\/]i18n[\\/]provider\.tsx$/.test(id)) return null;
      const words = locale ? Object.entries(await loadUiMessages(locale)).filter(([key]) => !code.includes(`"${key}":`)) : [];
      const out = locale
        ? code.replace("> = {\n", (start) => start + words.map(([key, text]) => `  ${JSON.stringify(key)}: ${JSON.stringify(text)},\n`).join(""))
        : code.replace("loadTasoMessages(tag)", "{}");
      if (out === code) this.error("Taso's words have no place in this file any more");
      return { code: out, map: null };
    },
  };
}

const PURE_REACT = ["forwardRef", "memo", "createContext", "lazy"];
const PURE_FACTORIES = ["lazyModule", "makeRoot", "makeSvg", "themeScriptFor", "BaseToast\\.createToastManager"];
function treeShakeable() {
  return {
    name: "kaeso-tree-shakeable",
    enforce: "pre" as const,
    transform(code: string, id: string) {
      if (!/\/src\/.*\.tsx?$/.test(id) || id.includes(".test.")) return null;
      let out = code
        .replace(
          /^([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)\.displayName = ("(?:[^"\\]|\\.)*");$/gm,
          'if (process.env.NODE_ENV !== "production") $1.displayName = $2;',
        )
        .replace(/= Object\.assign\(/g, "= /* @__PURE__ */ Object.assign(");
      const fromReact = [...code.matchAll(/^import \{([^}]*)\} from "react";$/gm)].flatMap((m) => m[1]!.split(",").map((s) => s.trim()));
      const pure = PURE_REACT.filter((name) => fromReact.includes(name));
      const callees = [...pure, ...PURE_FACTORIES];
      out = out.replace(new RegExp(`([=(,]\\s*)\\b(${callees.join("|")})(?=\\s*[<(])`, "g"), "$1/* @__PURE__ */ $2");
      return out === code ? null : { code: out, map: null };
    },
  };
}

// Each owner's mark ships as the file it is, in dist/brands with its hash in its name. Vite would write a library's pictures into
// its code, so their addresses are placeholders until the code is written; an app's bundler then finds each by its address.
function brandFiles(): Plugin {
  const marks = /new URL\("(?:\.\.\/)+brands\/([\w-]+)\/(\w+)(\.\w+)", import\.meta\.url\)\.href/g;
  const placeholder = /(["'`])kaeso-brand:([^"'`]+)\1/g;
  const root = resolve(import.meta.dirname, "brands");
  const files = new Map<string, Buffer>();
  return {
    name: "kaeso-brand-files",
    enforce: "pre",
    transform(code, id) {
      if (!id.endsWith("/src/components/kaeso/brands.ts")) return null;
      const out = code.replace(marks, (_, brand: string, theme: string, extension: string) => {
        const data = readFileSync(resolve(root, brand, theme + extension));
        const name = `${brand}${theme === "light" ? "" : `-${theme}`}.${createHash("sha256").update(data).digest("hex").slice(0, 8)}${extension}`;
        files.set(name, data);
        return JSON.stringify(`kaeso-brand:${name}`);
      });
      return { code: out, map: null };
    },
    generateBundle(_options, bundle) {
      for (const [name, source] of files) this.emitFile({ type: "asset", fileName: `brands/${name}`, source });
      for (const chunk of Object.values(bundle)) {
        if (chunk.type !== "chunk" || !chunk.code.includes("kaeso-brand:")) continue;
        const up = "../".repeat(chunk.fileName.split("/").length - 1) || "./";
        chunk.code = chunk.code.replace(placeholder, (_, _quote, name: string) => `new URL("${up}brands/${name}",import.meta.url).href`);
      }
    },
  };
}

const CLIENT_LIBRARIES = /^(react|react-dom|@base-ui\/react|@tanstack\/react-[\w-]+|react-day-picker)(\/|$)/;
/** Whether an import brings React: one of its libraries, or a file of Taso's for the browser. */
const isClientLibrary = (id: string) =>
  CLIENT_LIBRARIES.test(id) || (id.startsWith("@logicplanes/taso") && readFileSync(fileURLToPath(import.meta.resolve(id)), "utf8").startsWith('"use client"'));
const clientModules = new Set<string>();
function clientDirective(): Plugin {
  return {
    name: "kaeso-client-directive",
    buildEnd() {
      const known = new Map<string, boolean>();
      const isClient = (id: string): boolean => {
        const seen = known.get(id);
        if (seen !== undefined) return seen;
        known.set(id, false);
        const info = this.getModuleInfo(id);
        const client = info ? info.importedIds.some((dep) => isClientLibrary(dep) || isClient(dep)) : isClientLibrary(id);
        known.set(id, client);
        return client;
      };
      clientModules.clear();
      for (const id of this.getModuleIds()) if (isClient(id)) clientModules.add(id);
    },
  };
}

export default defineConfig({
  plugins: [react(), wordsInOneFile(), passedOnByName(), stripVariantDescriptions(), directIcons(), treeShakeable(), brandFiles(), clientDirective()],
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
    sourcemap: true,
    minify: true,
    lib: { entry: entries, formats: ["es"] },
    rolldownOptions: {
      external,
      output: {
        banner: (chunk) => {
          const rendered = Object.entries(chunk.modules)
            .filter(([, module]) => module.renderedLength > 0)
            .map(([id]) => id);
          // What it passes on from Taso has no code of its own, so the file it imports says it too.
          return [chunk.facadeModuleId, ...rendered].some((id) => id && clientModules.has(id)) || chunk.imports.some(isClientLibrary) ? '"use client";' : "";
        },
        entryFileNames: "[name].js",
        chunkFileNames: "chunks/[name]-[hash].js",
        preserveModules: false,
      },
    },
  },
});
