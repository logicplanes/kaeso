import { defineConfig, type Plugin, type Rollup } from "vite";
import { themeScript } from "@logicplanes/kaeso-ui";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { tanstackRouter } from "@tanstack/router-plugin/vite";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import { isAbsolute, join, relative, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { catalogs } from "./scripts/catalogs.mjs";

const gateway = process.env.KAESO_GATEWAY_URL ?? `http://127.0.0.1:${process.env.KAESO_GATEWAY_PORT ?? 18080}`;
const cacheDir = process.env.KAESO_VITE_CACHE ?? "node_modules/.vite";
const uiDist = fileURLToPath(new URL("./node_modules/@logicplanes/kaeso-ui/dist", import.meta.url));

function libraryBuild(): Plugin {
  const hash = createHash("sha256");
  for (const file of readdirSync(uiDist, { recursive: true, encoding: "utf8" })
    .filter((f) => f.endsWith(".js"))
    .sort())
    hash.update(file).update(readFileSync(join(uiDist, file)));
  return { name: `kaeso-ui-build-${hash.digest("hex").slice(0, 16)}` };
}

// Vite serves a linked workspace package's unlisted entries from dist, beside the pre-bundled copy: two copies of its contexts.
function libraryEntries(): string[] {
  const name = "@logicplanes/kaeso-ui";
  const exports = (JSON.parse(readFileSync(join(uiDist, "../package.json"), "utf8")) as { exports: Record<string, string | { import?: string }> }).exports;
  return Object.entries(exports).flatMap(([key, target]) => {
    const file = typeof target === "string" ? target : target.import;
    if (!file?.endsWith(".js")) return [];
    const [before = "", after = ""] = file.replace(/^\.\/dist\//, "").split("*");
    if (!key.includes("*")) return [key === "." ? name : `${name}${key.slice(1)}`];
    const dir = join(uiDist, before);
    if (!existsSync(dir)) return [];
    return readdirSync(dir)
      .filter((f) => f.endsWith(after) && !f.endsWith(".map"))
      .map((f) => `${name}${key.slice(1).replaceAll("*", f.slice(0, -after.length))}`);
  });
}

// What runs before the page is drawn: the theme, and the shape of the page that is on its way.
const earlyScript = themeScript + readFileSync(new URL("./src/boot.js", import.meta.url), "utf8").replace(/^\/\/.*\n/gm, "\n");

const THEME_INIT = "theme-init.js";
function themeInit(): Plugin {
  const file = THEME_INIT;
  return {
    name: "kaeso-theme-init",
    configureServer(server) {
      server.middlewares.use(`/${file}`, (_req, res) => {
        res.setHeader("content-type", "text/javascript");
        res.end(earlyScript);
      });
    },
    generateBundle() {
      this.emitFile({ type: "asset", fileName: file, source: earlyScript });
    },
    transformIndexHtml: () => [{ tag: "script", attrs: { src: `/${file}` }, injectTo: "head-prepend" }],
  };
}

// No page draws anything before this script is in. Named after what is in it, a browser keeps it like the console's other files
// instead of asking for it at every visit.
function nameEarlyScript(build: Rollup.PluginContext, bundle: Rollup.OutputBundle, finish: (script: string) => string): void {
  const early = bundle[THEME_INIT];
  const page = bundle["index.html"];
  const asked = `src="/${THEME_INIT}"`;
  if (early?.type !== "asset" || page?.type !== "asset" || !String(page.source).includes(asked))
    return build.error(`The build has no ${THEME_INIT}, or index.html asks for it in another way: see themeInit() in vite.config.ts`);
  const source = finish(String(early.source));
  const fileName = `assets/theme-init-${createHash("sha256").update(source).digest("base64url").slice(0, 8)}.js`;
  delete bundle["theme-init.js"];
  build.emitFile({ type: "asset", fileName, source });
  page.source = String(page.source).replace(asked, `src="/${fileName}"`);
}

// The console's Caddy writes every page's robots meta tag from the page's X-Robots-Tag header, which
// KAESO_SEARCH_ENGINES decides (deploy/console/Caddyfile); the comments hide the template where nothing fills it in.
const ROBOTS_META = '<!--{{with .RespHeader.Get "X-Robots-Tag"}}--><meta name="robots" content="{{html .}}" /><!--{{end}}-->';

function robotsMeta(): Plugin {
  return {
    name: "kaeso-robots-meta",
    apply: "build",
    transformIndexHtml: { order: "post", handler: (html) => html.replace("</head>", `${ROBOTS_META}</head>`) },
  };
}

// A shared link's page names its preview image in Open Graph tags, so chats and posts show it. The console's
// Caddy fills in the address from the request when it serves share.html (deploy/console/Caddyfile).
const SHARE_META =
  '<meta property="og:type" content="website" /><meta property="og:site_name" content="Kaeso" />' +
  '<meta property="og:title" content="Usage shared from Kaeso" /><meta name="twitter:card" content="summary_large_image" />' +
  '{{$proto := .Req.Header.Get "X-Forwarded-Proto"}}{{if not $proto}}{{$proto = "https"}}{{end}}' +
  '{{$image := printf "%s://%s/platform/v1/share/%s/image.png" $proto .Req.Host (placeholder "http.regexp.share.1")}}' +
  '<meta property="og:image" content="{{html $image}}" /><meta name="twitter:image" content="{{html $image}}" />';

function sharePreview(): Plugin {
  return {
    name: "kaeso-share-preview",
    apply: "build",
    enforce: "post",
    generateBundle: {
      order: "post",
      handler(_options, bundle) {
        const index = bundle["index.html"];
        if (index?.type !== "asset") throw new Error("kaeso-share-preview: the build has no index.html to copy for shared links");
        this.emitFile({ type: "asset", fileName: "share.html", source: String(index.source).replace("</head>", `${SHARE_META}</head>`) });
      },
    },
  };
}

function fontPreload(): Plugin {
  const name = "inter-latin-opsz-normal";
  let root = process.cwd();
  return {
    name: "kaeso-font-preload",
    configResolved(config) {
      root = config.root;
    },
    transformIndexHtml: {
      order: "post",
      handler: (_html, ctx) => {
        let href: string;
        if (ctx.bundle) {
          const font = Object.keys(ctx.bundle).find((f) => new RegExp(`(^|/)${name}-[\\w-]+\\.woff2$`).test(f));
          if (!font) throw new Error("kaeso-font-preload: the interface font isn't in the bundle; preload the one the stylesheet uses");
          href = `/${font}`;
        } else {
          const file = realpathSync(
            fileURLToPath(new URL(`./node_modules/@logicplanes/kaeso-ui/node_modules/@logicplanes/taso/dist/fonts/${name}.woff2`, import.meta.url)),
          );
          const path = relative(root, file);
          href = path.startsWith("..") || isAbsolute(path) ? `/@fs${file}` : `/${path.split(sep).join("/")}`;
        }
        return [
          { tag: "link", attrs: { rel: ctx.bundle ? "preload" : "prefetch", href, as: "font", type: "font/woff2", crossorigin: true }, injectTo: "head" },
        ];
      },
    },
  };
}

function uiEntryImports(): Plugin {
  const names = (src: string) =>
    [...src.matchAll(/export \{([^}]*)\}/g)].flatMap((m) =>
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
  const entries = new Map<string, string>();
  const iconExports = new Map<string, string>();
  const scan = (dir: string, prefix: string) => {
    if (!existsSync(`${uiDist}/${dir}`)) return;
    for (const f of readdirSync(`${uiDist}/${dir}`).filter((f) => f.endsWith(".js")))
      for (const n of names(readFileSync(`${uiDist}/${dir}/${f}`, "utf8"))) if (!entries.has(n)) entries.set(n, `${prefix}${f.replace(/\.js$/, "")}`);
  };
  const scanFile = (file: string, from: string) => {
    for (const n of names(readFileSync(`${uiDist}/${file}`, "utf8"))) if (!entries.has(n)) entries.set(n, from);
  };
  return {
    name: "kaeso-ui-entry-imports",
    apply: "build",
    enforce: "pre",
    async buildStart() {
      const { icons } = (await import(pathToFileURL(`${uiDist}/components/icon.js`).href)) as { icons: Record<string, unknown> };
      const drawings = (await import(pathToFileURL(`${uiDist}/drawings.js`).href)) as Record<string, unknown>;
      const byIcon = new Map(Object.entries(drawings).map(([name, icon]) => [icon, name]));
      iconExports.clear();
      for (const [meaning, icon] of Object.entries(icons)) {
        const name = byIcon.get(icon);
        if (name) iconExports.set(meaning, name);
      }
      entries.clear();
      scanFile("theme.js", "@logicplanes/kaeso-ui/theme");
      scanFile("utils.js", "@logicplanes/kaeso-ui/utils");
      for (const part of ["kaeso", "charts", "dashboard", "playground"]) scan(`components/${part}`, `@logicplanes/kaeso-ui/${part}/`);
      scan("components", "@logicplanes/kaeso-ui/");
      scan("blocks", "@logicplanes/kaeso-ui/blocks/");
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
      out = out.replace(/import\s*\{([^}]*)\}\s*from\s*["'](@logicplanes\/kaeso-ui(?:\/playground)?)["'];?/g, (whole, list: string, module: string) => {
        const groups = new Map<string, string[]>();
        for (const raw of list
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean)) {
          if (raw.startsWith("type ")) continue;
          if (raw === "icons" && icons.size && !/\bicons\b(?!\.)/.test(out.replace(whole, ""))) continue;
          const name = raw.split(/\s+as\s+/)[0] ?? raw;
          const from = entries.get(name) ?? module;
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

type BundleChunk = { type: string; imports?: string[]; facadeModuleId?: string | null };
const preloadGraph = { chunks: {} as Record<string, BundleChunk>, frame: new Set<string>(), shared: new Set<string>() };
const LATE = /\/src\/routes\/_app\/(settings\/instance\/|orgs\/\$org\/projects\/\$project\/playground\.tsx)/;
function closureOf(file: string, seen = new Set<string>()): Set<string> {
  const chunk = preloadGraph.chunks[file];
  if (seen.has(file) || !chunk) return seen;
  seen.add(file);
  for (const dep of chunk.imports ?? []) closureOf(dep, seen);
  return seen;
}
// The files the router splits off its routes load through src/shell/route-file.ts.
function routeFiles(): Plugin {
  return {
    name: "kaeso-route-files",
    transform(code, id) {
      if (!/\/src\/routes\/[^?]+\.tsx$/.test(id) || !code.includes("lazyRouteComponent(")) return null;
      const out = code.replace(
        /import \{ lazyRouteComponent \} from ["']@tanstack\/react-router["']/,
        'import { lazyRouteComponent } from "~/shell/route-file"',
      );
      if (out === code) this.error("The router's plugin imports lazyRouteComponent in another way now, so a route's file loads past src/shell/route-file.ts");
      return { code: out, map: null };
    },
  };
}

function routePreloads(): Plugin {
  return {
    name: "kaeso-route-preloads",
    apply: "build",
    generateBundle: {
      order: "pre",
      handler(_options, bundle) {
        preloadGraph.chunks = bundle as unknown as Record<string, BundleChunk>;
        const routes = Object.entries(preloadGraph.chunks).filter(
          ([, c]) => c.type === "chunk" && /\/src\/routes\/.*\?tsr-split=/.test(c.facadeModuleId ?? ""),
        );
        const frame = routes.find(([, c]) => /\/src\/routes\/_app\.tsx\?tsr-split=component/.test(c.facadeModuleId ?? ""));
        preloadGraph.frame = frame ? closureOf(frame[0]) : new Set();
        preloadGraph.shared = new Set(routes.filter(([, c]) => !LATE.test(c.facadeModuleId ?? "")).flatMap(([file]) => [...closureOf(file)]));
      },
    },
  };
}
function resolvePreloads(file: string, deps: string[], { hostId }: { hostId: string }): string[] {
  const id = preloadGraph.chunks[file]?.facadeModuleId ?? "";
  const loaded = closureOf(hostId);
  return deps.filter(
    (dep) => !loaded.has(dep) && !(/\/src\/routes\/_app\//.test(id) && preloadGraph.frame.has(dep)) && (!LATE.test(id) || preloadGraph.shared.has(dep)),
  );
}

// Vite writes the names of every page's files into the entry, to fetch what a page imports along with it: a sixth of the
// entry, and nothing the sign-in needs. The entry keeps the names of the sign-in's; the others go into a file of their own,
// which src/boot.js asks for beside the entry on every other page, and src/main.tsx once the sign-in is in.
const PAGE_FILES = "KAESO_PAGE_FILES";
const FILE_LIST = /const __vite__mapDeps=\(i,m=__vite__mapDeps,d=\(m\.f\|\|\(m\.f=(\[[^\]]*\])\)\)\)=>i\.map\(i=>d\[i\]\);/;
function pageFiles(): Plugin {
  return {
    name: "kaeso-page-files",
    apply: "build",
    enforce: "post",
    generateBundle: {
      order: "post",
      handler(_options, bundle) {
        const entry = Object.values(bundle).find((f) => f.type === "chunk" && f.isEntry);
        const [declared, list] = (entry?.type === "chunk" && FILE_LIST.exec(entry.code)) || [];
        if (entry?.type !== "chunk" || !declared || !list)
          return this.error("Vite writes the entry's list of files in another way now: see pageFiles() in vite.config.ts");
        const files = JSON.parse(list) as string[];
        const signIn: Record<number, string> = {};
        const imported = new Set<number>();
        for (const [, name, deps = ""] of entry.code.matchAll(/import\(`\.\/([\w.-]+)`\)[^`]*?__vite__mapDeps\(\[([\d,]*)\]\)/g)) {
          const chunk = bundle[`assets/${name}`];
          const first = chunk?.type === "chunk" && /\/src\/routes\/sign-in\.tsx/.test(chunk.facadeModuleId ?? "");
          // The file a page asks for itself needs no name here.
          for (const i of deps.split(",").filter(Boolean).map(Number)) {
            const file = files[i] as string;
            if (file === `assets/${name}`) continue;
            imported.add(i);
            // A stylesheet that isn't named isn't loaded at all.
            if (first || file.endsWith(".css")) signIn[i] = file;
          }
        }
        const names = files.map((f, i) => (imported.has(i) ? f.replace(/^assets\/|\.js$/g, "") : "")).join(" ");
        const source = `globalThis.kaesoFiles="${names}".split(" ").map(f=>f&&"assets/"+f+(f.endsWith(".css")?"":".js"))`;
        const fileName = `assets/page-files-${createHash("sha256").update(source).digest("base64url").slice(0, 8)}.js`;
        this.emitFile({ type: "asset", fileName, source });
        // Neighbouring files often load together. Their index differences repeat across routes and compress
        // better than absolute indices. Multiple stylesheets must keep their order, even for a negative difference.
        const offsets = (deps: string) => {
          const list = deps.split(",").filter(Boolean).map(Number);
          if (list.filter((i) => files[i]?.endsWith(".css")).length <= 1) {
            list.sort((a, b) => a - b);
          }
          return list
            .filter((i) => imported.has(i))
            .map((index, i, indices) => index - (indices[i - 1] ?? 0))
            .join(",");
        };
        const known = JSON.stringify(signIn).replace(/"(\d+)":/g, "$1:");
        entry.code = entry.code
          .replace(/__vite__mapDeps\(\[([\d,]*)\]\)/g, (_, deps: string) => `__vite__mapDeps([${offsets(deps)}])`)
          .replace(declared, `const __vite__mapDeps=(i,d=globalThis.kaesoFiles??${known},n=0)=>i.flatMap(i=>d[n+=i]||[]);`)
          .replace(PAGE_FILES, `/${fileName}`);
        nameEarlyScript(this, bundle, (script) => script.replace(PAGE_FILES, `/${fileName}`));
      },
    },
  };
}

export default defineConfig({
  cacheDir,
  plugins: [
    libraryBuild(),
    uiEntryImports(),
    routePreloads(),
    pageFiles(),
    catalogs(),
    themeInit(),
    fontPreload(),
    robotsMeta(),
    sharePreview(),
    tanstackRouter({
      target: "react",
      autoCodeSplitting: true,
      // Pending components stay out of the split: the router shows one without awaiting its chunk, so routes load them with React's
      // lazy() through lazyPending, whose preload() the router runs with the page.
      codeSplittingOptions: { defaultBehavior: [["loader"], ["component"], ["errorComponent"], ["notFoundComponent"]] },
      routesDirectory: "src/routes",
      generatedRouteTree: "src/routeTree.gen.ts",
    }),
    routeFiles(),
    react(),
    tailwindcss(),
  ],
  resolve: {
    alias: [
      { find: "~", replacement: fileURLToPath(new URL("./src", import.meta.url)) },
      { find: /^use-sync-external-store\/shim\/with-selector(\.js)?$/, replacement: "use-sync-external-store/with-selector.js" },
      { find: /^use-sync-external-store\/shim(\/index\.js)?$/, replacement: "react" },
    ],
  },
  server: {
    port: 3000,
    strictPort: true,
    proxy: {
      "/platform": { target: gateway, changeOrigin: false },
      "/v1": { target: gateway, changeOrigin: false },
      "/mcp": { target: gateway, changeOrigin: false },
      "/oauth": { target: gateway, changeOrigin: false },
      "/ingest": { target: gateway, changeOrigin: false },
      "/.well-known/oauth-": { target: gateway, changeOrigin: false },
    },
    warmup: {
      clientFiles: ["./src/main.tsx", "./src/routes/**/*.tsx", "./src/shell/*.tsx", "./src/features/**/*.tsx", "./src/kaeso/*.tsx", "!./src/**/*.test.tsx"],
    },
  },
  optimizeDeps: {
    include: [
      "react",
      "react-dom",
      "react-dom/client",
      "react/jsx-runtime",
      "react/jsx-dev-runtime",
      "@tanstack/react-query",
      "@tanstack/react-router",
      "openapi-fetch",
      ...libraryEntries(),
      "marked",
    ],
  },
  preview: {
    port: 3000,
    strictPort: true,
    proxy: { "/platform": gateway, "/v1": gateway, "/mcp": gateway, "/oauth": gateway, "/ingest": gateway, "/.well-known/oauth-": gateway },
  },
  build: {
    // Owners' marks stay files of their own: inlined, every page would load them all.
    assetsInlineLimit: (file) => (/[\\/]brands[\\/]/.test(file) ? false : undefined),
    target: "es2023",
    sourcemap: true,
    manifest: true,
    chunkSizeWarningLimit: 600,
    modulePreload: { polyfill: false, resolveDependencies: resolvePreloads },
    rolldownOptions: {
      output: {
        chunkFileNames: (chunk) =>
          chunk.isDynamicEntry || chunk.name === "framework" || chunk.name === "ui" ? "assets/[name]-[hash:7].js" : "assets/[hash:7].js",
        codeSplitting: {
          groups: [
            {
              name: "framework",
              test: /node_modules[\\/](react|react-dom|scheduler|@tanstack)[\\/]|[\\/]src[\\/]((api|auth|format)[\\/]|kaeso[\\/](key-sort|analytics[\\/]measures)\.ts)/,
              tags: ["$initial"],
            },
            {
              name: "ui",
              test: /[\\/](?:packages[\\/]ui|@logicplanes[\\/]taso)[\\/]dist[\\/](chunks[\\/](cn|button|logo|link|text|auth-layout|input-group|field|use-phone)-[\w-]+|components[\\/]auth-layout)\.js$|[\\/]src[\\/]shell[\\/](title\.ts|public-page\.tsx|missing\.tsx)$|[\\/](?:packages[\\/]ui|@logicplanes[\\/]taso)[\\/]dist[\\/]icons[\\/](alert|close|search)\.js$/,
            },
            { name: "gates", test: /[\\/]src[\\/](auth[\\/](route-gates|recent-sign-in-store)|shell[\\/](last|place)|api[\\/]queries[\\/]projects)\.ts$/ },
            // The browser sign-in and the app's bridge load together everywhere but on the Desktop page; split, they cost sign-in 0.2 kB.
            { name: "bridge", test: /[\\/]src[\\/](auth[\\/]app-sign-in|shell[\\/]desktop)\.ts$/ },
            // The request logs' ranking shares the overviews' lists; split, they cost each overview 0.3 kB.
            // So do the drawings of the button that swaps a chart for its table, which Analytics shares with them.
            {
              name: "dashboard",
              test: /[\\/](?:packages[\\/]ui|@logicplanes[\\/]taso)[\\/]dist[\\/](chunks[\\/](dashboard|swap-value|delta|rolling-number|skeleton)-[\w-]+|icons[\\/](trend|list))\.js$/,
            },
            // Every signed-in page loads the frame, and dialogs that load late need parts of it: split, those cost each page 0.9 kB.
            // The library's own formats are here and not with Taso's, which a German or Chinese sign-in loads without them.
            // The sidebar with its exact name: what it loads later is called app-sidebar-feel.
            // Only the library's files: with one of the console's own, this file and "shell" need each other, and the pages don't start.
            {
              name: "frame",
              test: /[\\/](?:packages[\\/]ui|@logicplanes[\\/]taso)[\\/]dist[\\/](chunks[\\/](app-frame|brand-wordmark|page-header|phone-nav-head|provider-marks|sidebar-context|sidebar-state|use-compact|use-stored-state|when-idle)-[\w-]+|chunks[\\/](app-sidebar|sidebar-menu-button|sidebar-toggle)-[\w-]{8}|icons[\\/](panel-left|question))\.js$|[\\/]packages[\\/]ui[\\/]dist[\\/]format\.js$/,
              includeDependenciesRecursively: false,
            },
            // Small helpers of Base UI and the router that every signed-in page loads and sign-in does not: a file of its own costs each about 0.1 kB, more than some hold.
            {
              name: "controls",
              test: /([\\/](?:packages[\\/]ui|@logicplanes[\\/]taso)[\\/]dist[\\/](chunks[\\/](keyboard|move-focus|use-scroll-fade|use-controllable)-[\w-]+|icons[\\/](menu|chevron-down|chevron-left|agent|home|lock|more|switcher|retry))\.js$)|[\\/]@base-ui[\\/](utils[\\/](isElementDisabled|visuallyHidden|useControlled|useTimeout|useOnMount)|react[\\/](floating-ui-react[\\/]hooks[\\/]useHoverShared|internals[\\/](useBaseUiId|serializeValue|stateAttributesMapping|TransitionStatusDataAttributes|useValueChanged|direction-context[\\/]DirectionContext|composite[\\/](constants|composite|item[\\/](CompositeItem|useCompositeItem)|list[\\/]\w+|root[\\/](useCompositeRoot|CompositeRoot))|field-(constants|root-context|register-control)[\\/]\w+|form-context[\\/]FormContext|labelable-provider[\\/]\w+)|field[\\/](control[\\/]FieldControlDataAttributes|item[\\/]FieldItemContext|root[\\/]useFieldValidation)))\.mjs$|[\\/]@tanstack[\\/]react-router[\\/]dist[\\/]esm[\\/](useLocation|useRouterState)\.js$/,
              includeDependenciesRecursively: false,
            },
            // Small parts of the signed-in shell, which every page there loads and sign-in doesn't.
            {
              name: "shell",
              test: /[\\/]src[\\/](shell[\\/](areas|org-header|project-header|use-phone|lazy-ready|create-action|whats-new-request|view-as-host|recent|palette-store|params|project-pages|early-keys|shown-place|create-org-host|pins|project-list)|api[\\/](in-time|queries[\\/](providers|credentials|whats-new|limits))|kaeso[\\/](provider-marks|providers|project-picture|org-money|tokens|usage-panels)|format[\\/](collate|docs|period|zone|buckets))\.tsx?$/,
              includeDependenciesRecursively: false,
            },
            // What every sheet on a phone shares, without what it imports. Split, each lazy part names two small files in place of
            // one, and those lists load with every page.
            {
              name: "sheets",
              test: /[\\/](?:packages[\\/]ui|@logicplanes[\\/]taso)[\\/]dist[\\/]chunks[\\/](phone-layer|swipe-dismiss)-[\w-]+\.js$/,
              includeDependenciesRecursively: false,
            },
            // What names the client behind a request, in the request logs and the audit log; one file for the same reason.
            {
              name: "clients",
              test: /[\\/]src[\\/](format[\\/]user-agent\.ts|kaeso[\\/]named-id\.tsx)$/,
              includeDependenciesRecursively: false,
            },
            // The drawings of the settings' pages, which also come with the names a page's outline may need.
            {
              name: "settings-drawings",
              test: /[\\/](?:packages[\\/]ui|@logicplanes[\\/]taso)[\\/]dist[\\/]icons[\\/](bell|building|devices|monitor|person|server|shield|webhook)\.js$/,
              includeDependenciesRecursively: false,
            },
            // Small drawings that no page loads first. A file of its own, each cost every page its name in that list, 0.5 kB together.
            {
              name: "drawings",
              test: /[\\/](?:packages[\\/]ui|@logicplanes[\\/]taso)[\\/]dist[\\/]icons[\\/](arrow-up|blocked|card|check|check-circle|chevron-up|code|download|filter|info|link|mail|minus|pencil|plus|refresh|sliders|sort|stop-square|swap|trash|undo|update|upload)\.js$/,
              includeDependenciesRecursively: false,
            },
          ],
        },
      },
    },
  },
});
