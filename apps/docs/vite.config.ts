import { defineConfig, type Plugin } from "vite";
import { themeScript } from "@logicplanes/kaeso-ui";
import { neutral } from "@logicplanes/kaeso-tokens";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { readFileSync, readdirSync, realpathSync } from "node:fs";
import { join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { writeSitePolicy } from "../../scripts/csp.mjs";
import { kaesoVersion } from "./scripts/content/docs.ts";
import { githubStars } from "./scripts/content/github.ts";
import { kaesoDocs } from "./scripts/content/plugin.ts";
import { uiEntries, uiImports, unusedUiParts } from "./scripts/ui-parts.ts";
import { localeScript } from "./src/i18n/preference.ts";
import { placesScript } from "./src/places.ts";

const root = fileURLToPath(new URL(".", import.meta.url));
const contentDir = process.env.KAESO_DOCS_CONTENT ?? "content";
const editBase = "https://github.com/logicplanes/kaeso/edit/dev/apps/docs/";
const siteUrl = "https://docs.kaeso.app";
const port = Number(process.env.KAESO_DOCS_PORT ?? 4480);

// The theme, the reader's language and where the page stands are settled before the first paint, from a file: the policy allows no inline script.
function headScript(): Plugin {
  const file = "head.js";
  const source = `${themeScript}\n${localeScript}\n${placesScript}\n`;
  return {
    name: "kaeso-head-script",
    applyToEnvironment: (environment) => environment.name === "client",
    configureServer(server) {
      server.middlewares.use(`/${file}`, (_req, res) => {
        res.setHeader("content-type", "text/javascript");
        res.end(source);
      });
    },
    generateBundle() {
      this.emitFile({ type: "asset", fileName: file, source });
    },
    transformIndexHtml: () => [{ tag: "script", attrs: { src: `/${file}` }, injectTo: "head" }],
  };
}

function themeColor(): Plugin {
  const canvas = neutral["bg-panel"];
  return {
    name: "kaeso-theme-color",
    applyToEnvironment: (environment) => environment.name === "client",
    transformIndexHtml: () =>
      (["light", "dark"] as const).map((scheme) => ({
        tag: "meta",
        attrs: { name: "theme-color", content: canvas[scheme], media: `(prefers-color-scheme: ${scheme})` },
        injectTo: "head" as const,
      })),
  };
}

function fontPreload(): Plugin {
  return {
    name: "kaeso-font-preload",
    apply: "build",
    applyToEnvironment: (environment) => environment.name === "client",
    transformIndexHtml: {
      order: "post",
      // The page arrives rendered, so a font that loads late reflows text already on screen: the code font too.
      handler: (_html, ctx) =>
        [/(^|\/)inter-latin-opsz-normal-[\w-]+\.woff2$/, /(^|\/)geist-mono-latin-wght-normal-[\w-]+\.woff2$/].map((pattern) => {
          const font = Object.keys(ctx.bundle ?? {}).find((f) => pattern.test(f));
          if (!font) throw new Error(`kaeso-font-preload: no font matches ${pattern} in the bundle; preload the one the stylesheet uses`);
          return { tag: "link", attrs: { rel: "preload", href: `/${font}`, as: "font", type: "font/woff2", crossorigin: true }, injectTo: "head" as const };
        }),
    },
  };
}

// After the pages are rendered into their HTML, so the policy covers what the HTML ends up holding.
function contentSecurityPolicy(): Plugin {
  return {
    name: "kaeso-content-security-policy",
    apply: "build",
    buildApp: {
      order: "post",
      async handler(builder) {
        const client = builder.environments.client;
        if (!client) throw new Error("kaeso-content-security-policy: the build has no browser environment");
        builder.config.logger.info(writeSitePolicy(resolve(client.config.root, client.config.build.outDir)));
      },
    },
  };
}

function uiEntryImports(): Plugin {
  const dist = fileURLToPath(new URL("./node_modules/@logicplanes/kaeso-ui/dist", import.meta.url));
  let entries = new Map<string, string>();
  const iconExports = new Map<string, string>();
  return {
    name: "kaeso-ui-entry-imports",
    apply: "build",
    enforce: "pre",
    async buildStart() {
      const { icons } = (await import(pathToFileURL(`${dist}/components/icon.js`).href)) as { icons: Record<string, unknown> };
      const drawings = (await import(pathToFileURL(`${dist}/drawings.js`).href)) as Record<string, unknown>;
      const byIcon = new Map(Object.entries(drawings).map(([name, icon]) => [icon, name]));
      iconExports.clear();
      for (const [meaning, icon] of Object.entries(icons)) {
        const name = byIcon.get(icon);
        if (name) iconExports.set(meaning, name);
      }
      entries = uiEntries(dist);
    },
    transform(code, id) {
      const file = id.split("?")[0] ?? id;
      if (!/\/src\/.*\.tsx?$/.test(file) || !code.includes("@logicplanes/kaeso-ui")) return null;
      const icons = new Set<string>();
      let out = code.replace(/\bicons\.(\w+)\b/g, (whole, meaning: string) => {
        const name = iconExports.get(meaning);
        if (!name) return whole;
        icons.add(name);
        return `__icon_${name}`;
      });
      out = out.replace(/import\s*\{([^}]*)\}\s*from\s*["']@logicplanes\/kaeso-ui["'];?/g, (whole, list: string) => {
        const groups = new Map<string, string[]>();
        for (const raw of list
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean)) {
          if (raw.startsWith("type ")) continue;
          if (raw === "icons" && icons.size && !/\bicons\b(?!\.)/.test(out.replace(whole, ""))) continue;
          const name = raw.split(/\s+as\s+/)[0] ?? raw;
          const from = entries.get(name) ?? "@logicplanes/kaeso-ui";
          groups.set(from, [...(groups.get(from) ?? []), raw]);
        }
        const iconImport = icons.size ? `import { ${[...icons].map((i) => `${i} as __icon_${i}`).join(", ")} } from "@logicplanes/kaeso-ui/drawings";` : "";
        icons.clear();
        return [...[...groups].map(([from, names]) => `import { ${names.join(", ")} } from "${from}";`), iconImport].filter(Boolean).join("\n");
      });
      return out === code ? null : { code: out, map: null };
    },
  };
}

// The library's stylesheet has the classes of all its parts. The site compiles only those of the parts its pages can load.
function uiPartStyles(): Plugin {
  const dist = realpathSync(fileURLToPath(new URL("./node_modules/@logicplanes/kaeso-ui/dist", import.meta.url)));
  const src = join(root, "src");
  let unused = new Set<string>();
  return {
    name: "kaeso-ui-part-styles",
    apply: "build",
    enforce: "pre",
    buildStart() {
      const entries = uiEntries(dist);
      const files = readdirSync(src, { recursive: true, encoding: "utf8" }).filter((f) => /\.tsx?$/.test(f) && !/\.test\.tsx?$/.test(f));
      unused = new Set(unusedUiParts(dist, new Set(files.flatMap((f) => uiImports(readFileSync(join(src, f), "utf8"), entries)))));
    },
    transform(code, id) {
      const file = id.split("?")[0] ?? id;
      if (file === join(src, "styles.css")) {
        // Their source maps hold the same classes.
        return { code: `${code}\n${[...unused].map((part) => `@source not "${relative(src, join(dist, part))}*";`).join("\n")}\n`, map: null };
      }
      return null;
    },
    generateBundle(_, bundle) {
      for (const chunk of Object.values(bundle)) {
        if (chunk.type !== "chunk") continue;
        for (const [id, module] of Object.entries(chunk.modules)) {
          const part = relative(dist, id.split("?")[0] ?? id);
          if (module.renderedLength && unused.has(part))
            this.error(`${part} is in the build, but its classes are not in the stylesheet: scripts/ui-parts.ts missed what loads it`);
        }
      }
    },
  };
}

export default defineConfig({
  cacheDir: process.env.KAESO_VITE_CACHE ?? "node_modules/.vite",
  plugins: [
    kaesoDocs({ root, contentDir, editBase, siteUrl, version: kaesoVersion(root), stars: () => githubStars({ token: process.env.GITHUB_TOKEN }) }),
    uiEntryImports(),
    uiPartStyles(),
    headScript(),
    themeColor(),
    fontPreload(),
    react(),
    tailwindcss(),
    contentSecurityPolicy(),
  ],
  resolve: {
    alias: [
      { find: "~", replacement: fileURLToPath(new URL("./src", import.meta.url)) },
      { find: /^use-sync-external-store\/shim\/with-selector(\.js)?$/, replacement: "use-sync-external-store/with-selector.js" },
      { find: /^use-sync-external-store\/shim(\/index\.js)?$/, replacement: "react" },
    ],
  },
  server: { port, strictPort: true },
  preview: { port, strictPort: true },
  optimizeDeps: {
    include: [
      "react",
      "react-dom",
      "react-dom/client",
      "react/jsx-runtime",
      "react/jsx-dev-runtime",
      "@tanstack/react-router",
      "@logicplanes/kaeso-ui",
      "@logicplanes/kaeso-ui/i18n",
      "@logicplanes/kaeso-ui/toast",
      "@logicplanes/kaeso-ui/command-palette",
    ],
  },
  build: {
    // A small file would go into the page's script and HTML, a diagram's light and dark drawing both; as files, a reader loads one.
    assetsInlineLimit: (file) => (/[\\/](diagrams|brands)[\\/]/.test(file) ? false : undefined),
    target: "es2023",
    sourcemap: true,
    manifest: true,
    modulePreload: { polyfill: false },
    rolldownOptions: {
      output: {
        chunkFileNames: (chunk) => (chunk.isDynamicEntry || chunk.name === "framework" ? "assets/[name]-[hash:7].js" : "assets/[hash:7].js"),
        codeSplitting: {
          groups: [
            { name: "framework", test: /node_modules[\\/](react|react-dom|scheduler|@tanstack)[\\/]/, tags: ["$initial"] },
            // Only a page with a provider's tile needs it; left alone, it goes into the frame every page loads.
            {
              name: "provider-tile",
              test: /[\\/](?:packages[\\/]ui|@logicplanes[\\/]taso)[\\/]dist[\\/]chunks[\\/](identity|badge|mark-tile)-[\w-]+\.js$/,
              includeDependenciesRecursively: false,
            },
          ],
        },
      },
    },
  },
});
