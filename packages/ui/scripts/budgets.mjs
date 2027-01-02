import { readFileSync, readdirSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { gzipSync } from "node:zlib";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const packageRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const dist = join(packageRoot, "dist");
const require = createRequire(join(packageRoot, "package.json"));
const { parseAst } = await import(require.resolve("vite"));
const { rolldown } = await import(createRequire(require.resolve("vite")).resolve("rolldown"));
/** What a page loads for one component, in kB gzipped and without the libraries the app has anyway (React, Base UI). */
const budgets = {
  "components/button.js": ["Button", 10.4],
  "components/menu.js": ["Menu", 11.2],
  "components/app-sidebar.js": ["AppSidebar", 14.7],
  "components/data-table.js": ["DataTable", 27.7],
};
const cssBudget = 30.8;

const kb = (n) => Math.round((n / 1024) * 10) / 10;
const failures = [];
const lines = [];
/** Bundles one name of an entry as an app would, Taso's part in it too, and gives back what loads at once: its size and its files. */
async function load(entry, name) {
  const app = "\0app";
  const bundle = await rolldown({
    input: app,
    platform: "browser",
    checks: { moduleLevelDirective: false },
    external: (id) => !/^[./\0]/.test(id) && !id.startsWith("@logicplanes/taso"),
    transform: { define: { "process.env.NODE_ENV": '"production"' } },
    plugins: [
      {
        name: "one-name-of-an-entry",
        resolveId: (id) => (id === app ? id : null),
        load: (id) => (id === app ? `import { ${name} } from ${JSON.stringify(join(dist, entry))}; globalThis.used = ${name};` : null),
      },
    ],
  });
  const { output } = await bundle.generate({ format: "esm", minify: true });
  await bundle.close();
  const chunks = new Map(output.filter((o) => o.type === "chunk").map((o) => [o.fileName, o]));
  const first = new Set([...chunks.values()].filter((o) => o.isEntry).map((o) => o.fileName));
  for (const file of first) for (const next of chunks.get(file).imports) if (chunks.has(next)) first.add(next);
  const loaded = [...first].map((file) => chunks.get(file));
  return {
    size: kb(loaded.reduce((sum, o) => sum + gzipSync(o.code).length, 0)),
    files: loaded.flatMap((o) => Object.entries(o.modules).filter(([, m]) => m.renderedLength > 0)).map(([id]) => id),
  };
}
for (const [entry, [name, limit]] of Object.entries(budgets)) {
  const { size, files } = await load(entry, name);
  lines.push(`${name}: ${size} kB gzipped (budget ${limit} kB, ${files.length} files)`);
  if (size > limit) failures.push(`${name} is ${size} kB gzipped, over its ${limit} kB budget`);
}
const PURE = /\/\*\s*[#@]__PURE__\s*\*\/\s*$/;
const DEV_ONLY = /^process\.env\.NODE_ENV !== "production"$/;
/** What a production build drops. The library's own build may join several of these with commas. */
const devOnly = (e, code) => e.type === "LogicalExpression" && e.operator === "&&" && DEV_ONLY.test(code.slice(e.left.start, e.left.end));
function pure(n, code) {
  if (!n) return true;
  switch (n.type) {
    case "Literal":
    case "Identifier":
    case "FunctionExpression":
    case "ArrowFunctionExpression":
      return true;
    case "TemplateLiteral":
      return n.expressions.every((e) => pure(e, code));
    case "ArrayExpression":
      return n.elements.every((e) => e && pure(e.type === "SpreadElement" ? e.argument : e, code));
    case "ObjectExpression":
      return n.properties.every((p) => p.type === "Property" && (!p.computed || pure(p.key, code)) && pure(p.value, code));
    case "MemberExpression":
      return !n.computed && (n.object.type === "Identifier" || (n.object.type === "MemberExpression" && pure(n.object, code)));
    case "UnaryExpression":
      return pure(n.argument, code);
    case "BinaryExpression":
    case "LogicalExpression":
      return pure(n.left, code) && pure(n.right, code);
    case "ConditionalExpression":
      return pure(n.test, code) && pure(n.consequent, code) && pure(n.alternate, code);
    case "CallExpression":
    case "NewExpression":
      return PURE.test(code.slice(Math.max(0, n.start - 40), n.start)) && n.arguments.every((a) => pure(a.type === "SpreadElement" ? a.argument : a, code));
    default:
      return false;
  }
}
const kept = [];
const walk = (d) => readdirSync(d).flatMap((f) => (statSync(join(d, f)).isDirectory() ? walk(join(d, f)) : f.endsWith(".js") ? [join(d, f)] : []));
for (const file of walk(dist)) {
  const code = readFileSync(file, "utf8");
  for (const s of parseAst(code).body) {
    const d = s.type === "ExportNamedDeclaration" || s.type === "ExportDefaultDeclaration" ? s.declaration : s;
    if (!d || ["ImportDeclaration", "ExportAllDeclaration", "FunctionDeclaration"].includes(d.type)) continue;
    const ok =
      d.type === "VariableDeclaration"
        ? d.declarations.every((x) => pure(x.init, code))
        : d.type === "ExpressionStatement"
          ? d.expression.type === "Literal" ||
            (d.expression.type === "SequenceExpression" ? d.expression.expressions : [d.expression]).every((e) => devOnly(e, code))
          : false;
    if (!ok) kept.push(`${file.slice(dist.length + 1)}: ${code.slice(s.start, s.end).replace(/\s+/g, " ").slice(0, 100)}`);
  }
}
lines.push(`tree-shaking: ${kept.length} module-level statements a bundler must keep`);
const guarded = walk(dist).filter((f) => /typeof process\b/.test(readFileSync(f, "utf8")));
lines.push(`development checks: ${guarded.length} files guard NODE_ENV with typeof process`);
for (const f of guarded)
  failures.push(`${f.slice(dist.length + 1)} guards process.env.NODE_ENV with typeof process: browser bundles keep its development checks`);
for (const k of kept) failures.push(`kept at module level (mark it pure or move it into a function): ${k}`);

for (const name of ["formatMessage", "useUiText", "useLocale", "matchUiLocale"]) {
  const { size, files } = await load("i18n.js", name);
  if (files.some((f) => f.endsWith("/dist/format.js"))) failures.push(`${name} brings format.js: an app that only formats messages would load the formatters`);
  else if (name === "formatMessage") lines.push(`i18n: formatMessage alone is ${size} kB gzipped, without the formatters`);
}

const css = gzipSync(readFileSync(join(dist, "styles.css"))).length;
lines.push(`styles.css: ${kb(css)} kB gzipped (budget ${cssBudget} kB)`);
if (kb(css) > cssBudget) failures.push(`styles.css is ${kb(css)} kB gzipped, over ${cssBudget} kB`);
for (const l of lines) console.log(`  ${l}`);
for (const f of failures) console.error(`  ✗ ${f}`);
console.log(failures.length ? `bundle budgets: ${failures.length} failures` : "bundle budgets: within budget");
process.exit(failures.length ? 1 : 0);
