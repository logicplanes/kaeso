import { readFileSync, readdirSync, writeFileSync, existsSync, mkdirSync, statSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";

const root = join(fileURLToPath(import.meta.url), "../..");
const SRC = join(root, "src");
const LOCALES = join(SRC, "i18n/locales");
export const TRANSLATED = ["de", "zh-CN"];
export const AREAS = [
  "common",
  "shell",
  "auth",
  "errors",
  "rights",
  "format",
  "kaeso",
  "signIn",
  "public",
  "account",
  "org",
  "orgHome",
  "instance",
  "project",
  "keys",
  "limits",
  "logs",
  "models",
  "playground",
];
const KEY = /^[a-z][a-zA-Z0-9]*(\.[a-z][a-zA-Z0-9]*)+$/;

function files(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "generated" || name === "locales" ? [] : files(path);
    return /\.(ts|tsx)$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : [];
  });
}

const literal = (n) => n && (ts.isStringLiteral(n) || ts.isNoSubstitutionTemplateLiteral(n));

function resolveImport(from, spec) {
  const base = spec.startsWith("~/") ? join(SRC, spec.slice(2)) : spec.startsWith(".") ? join(dirname(from), spec) : undefined;
  if (!base) return undefined;
  return [base, `${base}.ts`, `${base}.tsx`, join(base, "index.ts"), join(base, "index.tsx")].find((f) => existsSync(f) && statSync(f).isFile());
}

// Each source file's texts (the t() and tRich() calls of a file that imports them from ~/i18n), the files it imports,
// statically or when used (`first` are the static ones), and the route id it passes to createFileRoute.
function scan() {
  const found = new Map();
  for (const file of files(SRC)) {
    const text = readFileSync(file, "utf8");
    const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, file.endsWith("x") ? ts.ScriptKind.TSX : ts.ScriptKind.TS);
    const translates =
      !file.endsWith(join("i18n", "rich.tsx")) &&
      source.statements.some(
        (s) =>
          ts.isImportDeclaration(s) &&
          /(^~\/i18n(\/rich)?$|^\.\.?(\/\.\.)*\/i18n(\/rich)?$|^\.\/index$)/.test(s.moduleSpecifier.text) &&
          s.importClause?.namedBindings &&
          ts.isNamedImports(s.importClause.namedBindings) &&
          s.importClause.namedBindings.elements.some((e) => e.name.text === "t" || e.name.text === "tRich"),
      );
    const entry = { calls: [], imports: new Set(), first: new Set(), route: undefined };
    const where = (node) => `${relative(root, file)}:${source.getLineAndCharacterOfPosition(node.getStart()).line + 1}`;
    const visit = (node) => {
      const from =
        (ts.isImportDeclaration(node) && !node.importClause?.isTypeOnly) || (ts.isExportDeclaration(node) && !node.isTypeOnly)
          ? node.moduleSpecifier
          : ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword
            ? node.arguments[0]
            : undefined;
      const imported = literal(from) && resolveImport(file, from.text);
      if (imported) entry.imports.add(imported);
      if (imported && !ts.isCallExpression(node)) entry.first.add(imported);
      if (ts.isCallExpression(node) && ts.isIdentifier(node.expression)) {
        const name = node.expression.text;
        if (translates && (name === "t" || name === "tRich")) entry.calls.push({ node, where: where(node) });
        if (name === "createFileRoute" && literal(node.arguments[0])) entry.route = node.arguments[0].text;
      }
      ts.forEachChild(node, visit);
    };
    visit(source);
    found.set(file, entry);
  }
  return found;
}

export function extract(scanned = scan()) {
  const keys = new Map();
  const problems = [];
  for (const { calls } of scanned.values())
    for (const { node, where } of calls) {
      const [key, english] = node.arguments;
      if (!literal(key) || !literal(english)) problems.push(`${where}: t() takes a literal key and literal English`);
      else if (!KEY.test(key.text) || !AREAS.includes(key.text.split(".")[0]))
        problems.push(`${where}: "${key.text}" is not <area>.<words> with an area of ${AREAS.join(", ")}`);
      else {
        const seen = keys.get(key.text);
        if (seen && seen.english !== english.text) problems.push(`${where}: "${key.text}" is "${seen.english}" at ${seen.where}; one key, one English`);
        else if (!seen) keys.set(key.text, { english: english.text, where });
      }
    }
  return { keys, problems };
}

const ROUTES = join(SRC, "routes");
// Everything a page draws before its own route's texts are in: the entry, the root and signed-in frames, and src/shell,
// whose pending and error views stand in for a page that is still loading or failed. The shared words go with them.
const SHELL = [join(SRC, "main.tsx"), join(ROUTES, "__root.tsx"), join(ROUTES, "_app.tsx")];
const SHARED = join(SRC, "i18n", "common.ts");
// Its texts are most of what the first page would load, and only an error reads them, so they are a catalog of their own.
const ERRORS = join(SRC, "api", "gateway-errors.ts");

// Windows of the frame that open on a press or once in a while: their texts load with the first of them (src/shell/late-windows.ts).
// So does the window that shares a page, which draws all of a shared page small.
const LATE = [
  ...["announcements-dialog", "feedback-dialog", "palette-ui", "phone-search", "shortcut-sheet", "usage-report-notice", "whats-new-dialog"].map((name) =>
    join(SRC, "shell", `${name}.tsx`),
  ),
  join(SRC, "kaeso", "share-dialog.tsx"),
];

// The texts each language loads at start (the shell), with each route, and with the gateway's error messages: every text
// a route's file can reach through its imports, those it loads later included, less the shell's. Another route's file ends the walk; that route brings
// its own texts.
export function catalogPlan(scanned = scan()) {
  const reach = (start) => {
    const seen = new Set();
    const walk = (file) => {
      if (seen.has(file) || (file !== start && (file === ERRORS || LATE.includes(file) || (file.startsWith(ROUTES) && !SHELL.includes(file))))) return;
      seen.add(file);
      for (const next of scanned.get(file)?.imports ?? []) walk(next);
    };
    walk(start);
    return seen;
  };
  const textsOf = (reached) =>
    new Set(
      [...reached].flatMap((f) =>
        (scanned.get(f)?.calls ?? [])
          .map(({ node }) => node.arguments[0])
          .filter(literal)
          .map((k) => k.text),
      ),
    );
  const shellFiles = [...SHELL, SHARED, ...[...scanned.keys()].filter((f) => f.startsWith(join(SRC, "shell") + sep) && !LATE.includes(f))];
  const shell = new Set(shellFiles.flatMap((f) => [...textsOf(reach(f))]));
  const routes = new Map();
  const problems = [];
  for (const [file, { route, first }] of scanned) {
    if (first.has(ERRORS)) problems.push(`${relative(root, file)}: load the gateway's messages with loadGatewayErrors(), which waits for their texts`);
    if (!file.startsWith(ROUTES) || SHELL.includes(file)) continue;
    if (route === undefined) {
      problems.push(`${relative(root, file)}: a route file names its route with createFileRoute("…")`);
      continue;
    }
    const texts = [...textsOf(reach(file))].filter((k) => !shell.has(k)).sort();
    if (texts.length) routes.set(route, { file: relative(root, file).split(sep).join("/"), texts });
  }
  const errors = [...textsOf(reach(ERRORS))].filter((k) => !shell.has(k)).sort();
  const late = [...new Set(LATE.flatMap((f) => [...textsOf(reach(f))]))].filter((k) => !shell.has(k)).sort();
  return { shell: [...shell].sort(), errors, late, routes, problems };
}

const read = (path) => (existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : {});
const json = (o) => `${JSON.stringify(o, null, 2)}\n`;
const sorted = (entries) => Object.fromEntries([...entries].sort(([a], [b]) => (a < b ? -1 : 1)));

export function placeholders(message) {
  const found = new Set();
  const body = (i) => {
    while (i < message.length && message[i] !== "}") {
      if (message[i] !== "{") {
        i++;
        continue;
      }
      const m = /^\{\s*([a-zA-Z0-9_]+)\s*(?:,\s*(plural|select)\s*,)?/.exec(message.slice(i));
      if (!m) {
        i++;
        continue;
      }
      i += m[0].length;
      if (!m[2]) {
        found.add(m[1]);
        i = message.indexOf("}", i) + 1 || message.length;
        continue;
      }
      found.add(`${m[1]}:${m[2]}`);
      while (i < message.length) {
        while (/\s/.test(message[i] ?? "")) i++;
        if (message[i] === "}") {
          i++;
          break;
        }
        while (i < message.length && message[i] !== "{" && message[i] !== "}") i++;
        if (message[i] !== "{") continue;
        i = body(i + 1) + 1;
      }
    }
    return i;
  };
  body(0);
  return [...found].sort().join(" ");
}

export const SAME_AS_ENGLISH = new Set([
  "format.audit.kind.kpmr",
  "kaeso.audit.jsonLines",
  "kaeso.createKey.limit",
  "kaeso.createKey.limitNumber",
  "kaeso.providerKey.entraId",
  "kaeso.providerKey.gatewayId",
  "logs.inspector.microseconds",
  "logs.param.topK",
  "logs.param.topP",
  "org.sso.oidc",
  "org.webhooks.formatSlack",
  "orgHome.defaultGateway",
  "orgHome.mcp.headerValuePlaceholder",
  "playground.exportMarkdown",
  "project.tools.claudeCode",
]);

const visible = (text) =>
  text
    .replace(/`[^`]*`/g, " ")
    .replace(/https?:\/\/\S+/g, " ")
    .replace(/\{[^{}]*\}/g, " ")
    .replace(/\{[^{}]*\}/g, " ");

const INFORMAL = /(^|[^\p{L}])(du|dich|dir|dein|deine|deinen|deinem|deiner|deines)(?![\p{L}])/iu;
const HAN = "\\u4e00-\\u9fff";
const ASCII_BESIDE_HAN = new RegExp(`[${HAN}][,;:?!()]|[,;:?!(][${HAN}]`);

export function styleProblems(locale, key, english, translated) {
  const text = visible(translated);
  const problems = [];
  if (locale !== "en" && translated === english && !key.endsWith("Example") && !SAME_AS_ENGLISH.has(key)) {
    const words = text.match(/[A-Za-z]+/g) ?? [];
    const kept = locale === "de" ? words.length <= 1 : words.every((w) => w === "Kaeso" || /^[A-Z]{2,}$/.test(w));
    if (!kept) problems.push("is still the English");
  }
  if (/"/.test(text)) problems.push(`uses straight quotes; write ${locale === "de" ? "„…“" : "“…”"}`);
  if (locale === "de" && INFORMAL.test(text)) problems.push("says „du“; address the reader with „Sie“");
  if (locale === "zh-CN" && text.includes("你")) problems.push("says 你; address the reader with 您");
  if (locale === "zh-CN" && /(?<!身份)提供商|身份提供方/.test(text))
    problems.push("calls a provider 提供商 or 身份提供方; an identity provider is 身份提供商, a model provider 服务商");
  if (locale === "zh-CN" && ASCII_BESIDE_HAN.test(text)) problems.push("uses ASCII punctuation in Chinese text; use full-width punctuation");
  return problems;
}

export function check({ write = false } = {}) {
  const scanned = scan();
  const { keys, problems } = extract(scanned);
  problems.push(...catalogPlan(scanned).problems);
  const byArea = new Map(AREAS.map((a) => [a, new Map()]));
  for (const [key, { english }] of keys) byArea.get(key.split(".")[0]).set(key, english);
  for (const [key, { english }] of keys)
    for (const problem of styleProblems("en", key, english, english)) problems.push(`"${key}" ${problem} (${JSON.stringify(english)})`);
  for (const area of AREAS) {
    const path = join(LOCALES, "en", `${area}.json`);
    const want = json(sorted(byArea.get(area)));
    const have = existsSync(path) ? readFileSync(path, "utf8") : "";
    if (write && want !== have) {
      mkdirSync(join(LOCALES, "en"), { recursive: true });
      writeFileSync(path, want);
    } else if (want !== have) problems.push(`src/i18n/locales/en/${area}.json is not the source's English: run pnpm i18n --write`);
  }
  for (const locale of TRANSLATED) {
    for (const area of AREAS) {
      const file = `src/i18n/locales/${locale}/${area}.json`;
      const catalog = read(join(root, file));
      const english = byArea.get(area);
      for (const [key, text] of english) {
        const translated = catalog[key];
        if (typeof translated !== "string" || !translated.trim()) problems.push(`${file}: "${key}" is missing (${JSON.stringify(text)})`);
        else if (placeholders(translated) !== placeholders(text))
          problems.push(`${file}: "${key}" has placeholders {${placeholders(translated)}}, the English {${placeholders(text)}}`);
        else for (const problem of styleProblems(locale, key, text, translated)) problems.push(`${file}: "${key}" ${problem} (${JSON.stringify(translated)})`);
      }
      for (const key of Object.keys(catalog)) if (!english.has(key)) problems.push(`${file}: "${key}" is not used in the source`);
    }
  }
  return { keys: keys.size, problems };
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const { keys, problems } = check({ write: process.argv.includes("--write") });
  for (const p of problems) console.error(p);
  if (problems.length) {
    console.error(`i18n: ${problems.length} problem${problems.length === 1 ? "" : "s"}`);
    process.exit(1);
  }
  console.log(`i18n: ${keys} keys in English, German and Chinese`);
}
