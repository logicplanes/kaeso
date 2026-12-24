import { readFileSync, existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";
import { join, dirname, basename } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

// `languages` caps the same first load in German and Chinese, which adds the console's first texts, the route's own and
// the UI library's (see .vite/catalogs.json); most of those first texts are the gateway's error messages. 1.2 kB of each
// language's ceiling are the feedback dialog's texts and the gateway's feedback messages (1.15 kB in German, 1.2 kB in Chinese).
export const BUDGETS = [
  // Every gateway message has a rule in api/gateway-errors.ts, and the rules and the English error catalog load with
  // the entry, so the sign-in page grows a little with each new message. The entry also names each route's loader.
  // 2.1 kB of the ceiling (2.7 kB in German and Chinese) are the app for Mac's browser sign-in: the check for the app's
  // shell, the Continue in browser screen with its texts, and the link to a password instead. 0.1 kB (up to 0.35 kB in German
  // and Chinese) are the /device route's name and the gateway's two messages about a device's code, on every budget here.
  // 0.15 kB are the route of the Kaeso apps' Desktop page, its name in German and Chinese, and the bridge's check for updates.
  // 0.4 kB in German and 0.45 kB in Chinese are the gateway's 17 messages about classify steps, route labels and their filter.
  // 0.05 kB (0.25 kB in German and Chinese) are the gateway's messages about identity provider tokens and their entries.
  // 0.1 kB in German and Chinese are the gateway's messages about a key's tool and inference access and an eval's key.
  // 0.1 kB in German and Chinese covers the gateway message about agents granting tools.use, which loads with the entry.
  // 0.5 kB (0.6 kB in German and Chinese) are View as: the previewed rights in place of the session's and the client's
  // refusal of every change, with its message; they sit in the client, so every budget here carries them.
  // 0.05 kB (0.35 kB in German, 0.3 kB in Chinese) are the gateway's six messages about keys created for other members
  // and the audit log's names for those keys.
  // 0.6 kB (0.7 kB in German and Chinese) are the app for Mac's tabs, as far as a browser loads them: the tab a page's title
  // reports to, the start that loads the tabs only in a window that draws them, and the library's measuring hooks, which
  // keep their numbers while a tab behind another hides its page.
  // 0.1 kB in German and Chinese are each message rule's words around its placeholders, checked before its pattern.
  // 0.1 kB in German and Chinese is the formatters' cache, which keeps one Intl formatter per language and options.
  // 0.15 kB in German and 0.2 kB in Chinese are the gateway's messages about what groups give, which load with the entry.
  // 0.15 kB in German and Chinese are the gateway's messages about the request log's repository and branch filters.
  // 0.6 kB in German and 0.5 kB in Chinese are the gateway's 16 messages about project prices and the right to change them.
  // 0.05 kB in German are the gateway's messages about the request log's group filter.
  // 0.05 kB in German and Chinese are the Models page's address keys for its Prices tab, which the route tree loads with the entry.
  // 0.3 kB in German and Chinese are the gateway's messages about the limits of groups.
  // 0.05 kB in German and Chinese are the gateway's messages about the search cap and the audit log's names for its change.
  { name: "sign-in", route: "src/routes/sign-in.tsx", target: 120, ceiling: 148.95, languages: { de: 207.8, "zh-CN": 206.4 } },
  // The project overview names the sources that report observed requests among its keys, loads the routes' loaders' names,
  // and holds the room of its lists and notes while they load. Every page's sidebar draws its search row's key caps and
  // each project's colour from one map. 0.21 kB of the ceiling are the sidebar's Prompts and Evals entries with
  // their icons (65 B, 72 B) and the Evals route (91 B). 0.05 kB are the names of three chunks the feedback dialog
  // shares with pages (the Collapsible, React Query's mutations, browser names), which the entry's preload lists carry.
  // 0.15 kB are Vite 8.4's preload helper, which loads a failed CSS file again when its import is retried
  // (vitejs/vite#23710), and React Query 5.108.4's fixes for select and placeholder results. 0.04 kB are the request
  // log's client session filters, which its address takes, and the gateway's messages about them. 0.8 kB are the
  // sidebar's head and foot: switchers with a 28px picture, a letter on each project's tile in the ink that keeps 4.5:1
  // on it, the quiet up link with its rail tooltip, the settings filter row, menus as wide as their row, and the watch
  // that drops the scroll lines when the rows change. 0.1 kB are the app for Mac's bridge in the shell (its appearance and
  // the Switch item in the account menu) and the sidebar head's tooltip with a cut name. 0.2 kB (0.4 kB in German) are the
  // app's browser sign-in in the shell and the gateway's messages about it. 0.05 kB are sidebar groups that can open
  // around the current page (the docs site's sidebar). 0.1 kB (0.15 kB in German and Chinese) are the route of the Kaeso
  // apps' Desktop page and its name.
  // 0.05 kB (0.1 kB in Chinese) are buttons that say to screen readers they open a new tab, as links do.
  // 0.45 kB in German and 0.5 kB in Chinese are the gateway's messages about classify steps and route labels, as on sign-in.
  // 0.05 kB (0.3 kB in German and Chinese) are the gateway's messages about identity provider tokens, as on sign-in,
  // and the audit log's name for their entries. 0.1 kB in German and Chinese are the gateway's messages about a key's tool
  // and inference access and an eval's key, as on sign-in. 0.05 kB in Chinese are the frame's page as a panel set inside
  // it and the sidebar on the frame's ground. 1 kB (1.15 kB in German and Chinese) are View as, as on
  // sign-in, with the shell's host for its banner and the project list of the previewed member. 0.1 kB (0.15 kB in
  // Chinese) are the organization sidebar's Administration group: Members, Limits, Audit log and Settings.
  // 0.5 kB in German and 0.4 kB in Chinese are the gateway's messages about keys created for other members, as on sign-in.
  // 1.35 kB (1.45 kB in German and Chinese) are the app for Mac's tabs as on sign-in, with AppFrame's title band for them,
  // placed before the page measures it, and the frame that renders once around every tab's page.
  // 0.1 kB (0.15 kB in German and Chinese) are the phone bar's lead: the organization's switcher, or Back to app in settings, at its
  // left, beside the tabs' band. 0.15 kB are the formatters' cache. 0.25 kB in German and Chinese are the gateway's messages
  // about groups and the audit log's names of group events. 0.3 kB in German and 0.25 kB in Chinese are the gateway's messages
  // about limits of each agent session, as on sign-in, and the names of their period and kinds. 0.35 kB in Chinese (and 0.5 kB in
  // German on the org overview, 0.4 kB in German on the project overview and 0.35 kB on sign-in) are the words of agent
  // protection, its refusals and its audit events. 0.25 kB more are the stopped sessions' error kind, audit events and the gateway's messages about stopping them.
  // 0.15 kB in German and Chinese are the gateway's messages about what groups give, as on sign-in.
  // 0.1 kB in German and 0.05 kB in Chinese are the gateway's messages about the request log's repository and branch filters, as on sign-in.
  // 0.65 kB in German and 0.5 kB in Chinese are the gateway's messages about project prices, as on sign-in.
  // 0.05 kB (also in German and Chinese) are the Models page's address keys for its Prices tab, as on sign-in, and 0.15 kB
  // (0.1 kB in Chinese) headroom, so the next small change to the entry doesn't trip it.
  // 0.05 kB in German and Chinese are the gateway's messages about the search cap, as on sign-in.
  {
    name: "project overview",
    route: "src/routes/_app/orgs/$org/projects/$project/index.tsx",
    also: ["src/auth/route-gates.ts"],
    target: 180,
    // 0.05 kB is the request log's group filter in its route's search and the gateway's message about it; 0.1 kB more
    // is room, which it left at 34 B. 0.15 kB are the words of group limits in the shared labels (a group's limit, each
    // member's), and room.
    // 1.4 kB (1.6 kB in German, 1.5 kB in Chinese) are the lead chart's head on both overviews: the metric tabs, the legend
    // and the buckets that are still filling. The chart itself loads beside the data.
    ceiling: 226.7,
    // 0.1 kB more in Chinese is room for the gateway's messages about what groups give, which left 40 B here.
    // 0.05 kB in German are the gateway's messages about the request log's group filter, as on sign-in.
    // 0.3 kB in German and Chinese are the gateway's messages about the limits of groups, as on sign-in.
    languages: { de: 288.25, "zh-CN": 286.9 },
  },
  // The org overview holds placeholders of its late parts and starts those parts with the route, so it doesn't jump.
  // Its sidebar draws the search row's key caps and each project's colour too, and the entry names the Prompts and
  // Evals pages in the project sidebar: 0.22 kB of the ceiling are those entries with their icons (66 B, 62 B) and the
  // Evals route (92 B), and 0.04 kB the names of the chunks the feedback dialog shares with pages. 0.15 kB are Vite 8.4's
  // preload helper and React Query 5.108.4, and 0.04 kB the request log's client session filters, as on the project overview.
  // 0.6 kB are the sidebar's head and foot, 0.05 kB the app for Mac's bridge and the head's tooltip, as on the project
  // overview, and 0.05 kB dashboards that lay their columns out by their own width; 0.2 kB are the app's browser sign-in.
  // 0.05 kB (in English and Chinese) are the sidebar's scroll lines moving from its root to the bands on either side of
  // its list, which remember the band they marked, so the line under the top sits under the search, not on it. 0.1 kB
  // (0.15 kB in German and Chinese) are the Desktop page's route and name, as on the project overview. 0.05 kB in
  // Chinese are buttons that say to screen readers they open a new tab, as links do. 0.05 kB (0.45 kB in German, 0.5 kB in
  // Chinese) are the gateway's messages about classify steps and route labels, as on sign-in. 0.05 kB (0.3 kB in German and
  // Chinese) are the gateway's messages about identity provider tokens, as on sign-in, and the audit log's name for their
  // entries. 0.1 kB in German and Chinese are the gateway's messages about a key's tool and inference access and an
  // eval's key, as on sign-in. 0.05 kB in German and Chinese are the frame's page as a panel, as on the project overview. 1 kB (1.15 kB in German and 1.2 kB in Chinese)
  // are View as and 0.1 kB (0.15 kB in German) the Administration group, as on the project overview.
  // 0.5 kB in German and 0.4 kB in Chinese are the gateway's messages about keys created for other members, as on sign-in.
  // 1.35 kB (1.45 kB in German and Chinese) are the app for Mac's tabs, their title band and the frame, as on the project overview.
  // 0.1 kB are the phone bar's lead and 0.15 kB the formatters' cache, as on the project overview. 0.25 kB in German and
  // 0.35 kB in Chinese are the gateway's messages about groups, what they give, and the audit log's names of group events.
  // 0.15 kB more in German are the gateway's messages about what groups give, as on sign-in. 0.1 kB in German and 0.05 kB in
  // Chinese are the gateway's messages about the request log's repository and branch filters, as on the project overview.
  // 0.65 kB in German and 0.5 kB in Chinese are the gateway's messages about project prices, as on sign-in.
  // 0.15 kB more in Chinese are the gateway's messages about what groups give, which outgrew the ceiling by 13 B, and room.
  // 0.05 kB (and 0.05 kB more in German and Chinese) are the request log's group filter in its route's search and the
  // gateway's messages about it, as on the project overview; 0.1 kB more is room, which it left at 45 B.
  // 0.3 kB in German and Chinese are the gateway's messages about the limits of groups, as on sign-in.
  // 0.1 kB are the words of group limits in the shared labels, as on the project overview.
  // 0.05 kB (also in German and Chinese) are the Models page's address keys for its Prices tab, as on sign-in, and 0.15 kB
  // (0.1 kB in Chinese) headroom, as on the project overview.
  // 0.05 kB in German and Chinese are the gateway's messages about the search cap, as on sign-in.
  { name: "org overview", route: "src/routes/_app/orgs/$org/index.tsx", target: 185, ceiling: 228.4, languages: { de: 289.85, "zh-CN": 288.5 } },
];

const CATALOGS = ".vite/catalogs.json";

const HASH_CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const HASH = /^[\w-]{6,16}$/;
// The UI library ships prebuilt chunks with hashes of their own, which reach the console's chunk names and source maps.
const LIBRARY_CHUNK = /(\/dist\/chunks\/[^/]*)-[\w-]{8}(\.js)$/;
// One set of stand-ins gzips up to ~0.1 kB away from the average; the mean of 16 sets is within ~15 B of it.
const DRAWS = 16;

const withoutLibraryHash = (path) => path.replace(LIBRARY_CHUNK, "$1$2");

// Drawn the way Rolldown draws a hash (`encode_hash_with_base`): a 128-bit number in base 64, most significant digit
// first, at least 21 digits. Its first digit is mostly B, C or D, which gzip notices; uniform letters would count ~0.2 kB more.
export function standIn(seed, length) {
  let n = BigInt(`0x${createHash("sha256").update(seed).digest("hex").slice(0, 32)}`);
  let digits = "";
  for (; n > 0n; n >>= 6n) digits = HASH_CHARS[Number(n & 63n)] + digits;
  return digits.padStart(21, HASH_CHARS[0]).slice(0, length);
}

// A chunk's content hash covers every chunk it imports, and the entry names nearly every chunk, so a change anywhere
// renames every chunk a route loads first, and the new names gzip a little differently. Each hash is measured as a
// stand-in of the same length that depends only on which file it names (its source, or a shared chunk's modules), so
// a route's number moves only when the bytes it loads do. `draw` picks one of several sets of stand-ins.
export function steadyNames(manifest, sourcesOf) {
  const owners = new Map();
  for (const [key, chunk] of Object.entries(manifest)) if (!owners.has(chunk.file)) owners.set(chunk.file, { key, chunk });
  for (const [key, chunk] of Object.entries(manifest))
    for (const kind of ["css", "assets"])
      for (const [i, file] of (chunk[kind] ?? []).entries()) if (!owners.has(file)) owners.set(file, { key, chunk, kind, i });

  const files = new Map();
  for (const [file, { key, chunk, kind, i }] of owners) {
    const base = basename(file);
    const dot = base.lastIndexOf(".");
    const stem = base.slice(0, dot);
    // Named chunks and assets are `<name>-<hash>`, a CSS file takes its chunk's name, and a shared chunk is its hash alone.
    const name = chunk.name ?? (kind || key.startsWith("_") ? undefined : basename(key).replace(/\.[^.]*$/, ""));
    const prefix = name && stem.startsWith(`${name}-`) ? name : undefined;
    const hash = prefix ? stem.slice(prefix.length + 1) : stem;
    if (!HASH.test(hash)) throw new Error(`budget: can't tell the content hash in ${file}; teach scripts/budget.mjs the file name pattern`);
    const library = !kind && prefix !== undefined && LIBRARY_CHUNK.test(key) && basename(key, ".js") === prefix;
    const identity = () => {
      if (!key.startsWith("_")) return kind ? `${withoutLibraryHash(key)}|${kind}|${i}` : withoutLibraryHash(key);
      const modules = sourcesOf(chunk.file);
      // Rolldown names a shared chunk after one of its modules, which may be a library chunk with its hash.
      const named = modules.find((s) => LIBRARY_CHUNK.test(s) && basename(s, ".js") === chunk.name);
      const own = `${named ? basename(withoutLibraryHash(named), ".js") : (chunk.name ?? "")}|${modules.map(withoutLibraryHash).sort().join("|")}`;
      return kind ? `${own}|${kind}|${i}` : own;
    };
    files.set(base, { prefix, library, length: hash.length, ext: base.slice(dot), identity });
  }

  let identities;
  const identify = () => {
    const found = new Map();
    const counts = new Map();
    for (const [base, f] of files) {
      const id = f.identity();
      const seen = counts.get(id) ?? 0;
      counts.set(id, seen + 1);
      found.set(base, seen ? `${id}#${seen}` : id);
    }
    return found;
  };
  const steadyName = (base, draw) => {
    const { prefix, library, length, ext } = files.get(base);
    const seed = `${draw}|${(identities ??= identify()).get(base)}`;
    const head = library ? `${prefix.slice(0, -8)}${standIn(`${seed}|library`, 8)}-` : prefix ? `${prefix}-` : "";
    return `${head}${standIn(seed, length)}${ext}`;
  };

  return (code, draw = 0) =>
    code.replace(/[\w.-]+/g, (token) => {
      if (files.has(token)) return steadyName(token, draw);
      const map = token.endsWith(".map") ? token.slice(0, -4) : undefined;
      return map && files.has(map) ? `${steadyName(map, draw)}.map` : token;
    });
}

export function checkBudgets({ root = ROOT, dist = join(root, "dist"), budgets = BUDGETS } = {}) {
  const manifest = JSON.parse(readFileSync(join(dist, ".vite/manifest.json"), "utf8"));
  const notes = [];
  const problems = [];

  const routeChain = (route) => {
    const parts = route.replace(/^src\/routes\//, "").split("/");
    const chain = ["src/routes/__root.tsx"];
    for (let i = 1; i < parts.length; i++) {
      const dir = `src/routes/${parts.slice(0, i).join("/")}`;
      chain.push(`${dir}.tsx`, `${dir}/route.tsx`);
    }
    return [...chain, route].filter((f) => existsSync(join(root, f)));
  };
  const closure = (key, seen = new Set()) => {
    if (seen.has(key) || !manifest[key]) return seen;
    seen.add(key);
    for (const dep of manifest[key].imports ?? []) closure(dep, seen);
    return seen;
  };
  const maps = new Map();
  const sources = (file) => {
    if (!maps.has(file)) maps.set(file, existsSync(join(dist, `${file}.map`)) ? JSON.parse(readFileSync(join(dist, `${file}.map`), "utf8")).sources : []);
    return maps.get(file);
  };
  let steady;
  try {
    steady = steadyNames(manifest, sources);
  } catch (error) {
    return { notes, problems: [error.message] };
  }
  const sizes = new Map();
  const gz = (file) => {
    if (!sizes.has(file)) {
      const code = readFileSync(join(dist, file), "latin1");
      let sum = 0;
      for (let draw = 0; draw < DRAWS; draw++) sum += gzipSync(Buffer.from(steady(code, draw), "latin1")).length;
      sizes.set(file, sum / DRAWS);
    }
    return sizes.get(file);
  };
  const chunkOf = (src) => (manifest[src] ? src : Object.keys(manifest).find((k) => sources(manifest[k].file).some((s) => s === src || s.endsWith(`/${src}`))));
  const entry = Object.keys(manifest).find((k) => manifest[k].isEntry);
  const initial = closure(entry);

  const pageCode = [...initial]
    .map((k) => manifest[k]?.file)
    .filter((f) => f?.endsWith(".js"))
    .flatMap((f) => sources(f).filter((s) => /(^|\/)src\/features\//.test(s)));
  if (pageCode.length) problems.push(`budget: the entry, which every page loads first, holds page code: ${pageCode.join(", ")}`);

  for (const b of budgets) {
    if (!existsSync(join(root, b.route))) {
      problems.push(`budget: ${b.name}: ${b.route} doesn't exist; point the budget at the route's file`);
      continue;
    }
    const routeKeys = routeChain(b.route).flatMap((r) => Object.keys(manifest).filter((k) => k === r || k.startsWith(`${r}?`)));
    if (!routeKeys.some((k) => k === b.route || k.startsWith(`${b.route}?`))) {
      problems.push(`budget: ${b.name}: ${b.route} isn't in the build`);
      continue;
    }
    const also = (b.also ?? []).map((src) => ({ src, key: chunkOf(src) }));
    const missing = also.filter((a) => !a.key).map((a) => a.src);
    if (missing.length) {
      problems.push(`budget: ${b.name}: ${missing.join(", ")} isn't in the build`);
      continue;
    }
    const keys = new Set(initial);
    for (const k of [...routeKeys, ...also.map((a) => a.key)]) closure(k, keys);
    const bytesOf = (set) =>
      Math.round(
        [...set]
          .map((k) => manifest[k]?.file)
          .filter((f) => f?.endsWith(".js"))
          .reduce((sum, f) => sum + gz(f), 0),
      );
    const bytes = bytesOf(keys);
    const kb = bytes / 1024;
    const left = Math.round(b.ceiling * 1024) - bytes;
    const target = kb <= b.target ? "within the target" : `target ${b.target} kB not met`;
    const ceiling = left >= 0 ? `ok, ${left} B left` : `EXCEEDED by ${-left} B`;
    (left >= 0 ? notes : problems).push(`budget: ${b.name}: ${kb.toFixed(1)} kB gzipped JS; ceiling ${b.ceiling} kB ${ceiling}; ${target}`);
    for (const [language, limit] of Object.entries(b.languages ?? {})) {
      const files = languageFiles(language, routeChain(b.route));
      if (typeof files === "string") {
        problems.push(`budget: ${b.name} (${language}): ${files}`);
        continue;
      }
      const all = new Set(keys);
      for (const k of files) closure(k, all);
      const total = bytesOf(all);
      const room = Math.round(limit * 1024) - total;
      (room >= 0 ? notes : problems).push(
        `budget: ${b.name} (${language}): ${(total / 1024).toFixed(1)} kB gzipped JS; ceiling ${limit} kB ${room >= 0 ? `ok, ${room} B left` : `EXCEEDED by ${-room} B`}`,
      );
    }
  }
  return { notes, problems };

  // What a German or Chinese first paint loads besides the English one: the console's shell texts and those of each route
  // on the way to the page, the code that loads them, and the UI library's texts.
  function languageFiles(language, chain) {
    const report = existsSync(join(dist, CATALOGS)) ? JSON.parse(readFileSync(join(dist, CATALOGS), "utf8"))[language] : undefined;
    if (!report) return `the build has no catalogs in ${CATALOGS}`;
    const byFile = new Map(Object.entries(manifest).map(([k, c]) => [c.file, k]));
    const loader = "src/i18n/translated.ts";
    const library = [...closure(loader)]
      .flatMap((k) => manifest[k].dynamicImports ?? [])
      .find((k) => new RegExp(`/dist/chunks/${language}-[\\w-]+\\.js$`).test(k));
    const catalogs = [report.shell, ...chain.map((r) => report.routes[r]).filter(Boolean)].map((f) => byFile.get(f));
    if (!manifest[loader] || !library || catalogs.some((k) => !k)) return "can't find the chunks that load its texts";
    return [loader, library, ...catalogs];
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const { notes, problems } = checkBudgets();
  for (const n of notes) console.log(n);
  for (const p of problems) console.error(p);
  if (problems.length) process.exit(1);
}
