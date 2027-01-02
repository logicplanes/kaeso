import { readdirSync, readFileSync, writeFileSync, writeSync, mkdirSync, rmSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
import ts from "typescript";
import { exampleReader, importLines } from "./example-code.mjs";
import { pagesWithoutVariants } from "../../../packages/ui/scripts/variant-exports.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const demosDir = join(root, "src/demos");
const genDir = join(root, "src/generated");
const pagesDir = join(root, "src/pages/components");
const ui = join(root, "../../packages/ui");
mkdirSync(genDir, { recursive: true });

const registry = join(ui, "ai/component-registry.json");
if (!existsSync(registry)) execFileSync("node", [join(ui, "scripts/registry.mjs")], { stdio: "inherit" });

function literal(node, where) {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return node.text;
  if (ts.isNumericLiteral(node)) return Number(node.text);
  if (node.kind === ts.SyntaxKind.TrueKeyword) return true;
  if (node.kind === ts.SyntaxKind.FalseKeyword) return false;
  if (ts.isArrayLiteralExpression(node)) return node.elements.map((e, i) => literal(e, `${where}[${i}]`));
  if (ts.isObjectLiteralExpression(node)) {
    const o = {};
    for (const p of node.properties) {
      if (!ts.isPropertyAssignment(p)) throw new Error(`${where}: ${p.getText()} is not a plain property`);
      const key = p.name.getText().replace(/^["']|["']$/g, "");
      o[key] = literal(p.initializer, `${where}.${key}`);
    }
    return o;
  }
  if (ts.isAsExpression(node) || ts.isSatisfiesExpression(node)) return literal(node.expression, where);
  throw new Error(`${where}: ${node.getText()} is not a literal`);
}

// The first line starts where the code does, so the lines after it say how far the whole stands in.
function dedent(text) {
  const [first, ...rest] = text.replace(/^\n+|\s+$/g, "").split("\n");
  const indent = Math.min(...rest.filter((l) => l.trim()).map((l) => l.match(/^ */)[0].length));
  return [first, ...rest.map((l) => l.slice(Number.isFinite(indent) ? indent : 0))].join("\n");
}

function codeOf(fn, src) {
  const body = fn.body;
  if (!body) return "";
  const stmts = body.statements;
  if (stmts.length === 1 && ts.isReturnStatement(stmts[0]) && stmts[0].expression) {
    let e = stmts[0].expression;
    if (ts.isParenthesizedExpression(e)) e = e.expression;
    return dedent(src.slice(e.getStart(), e.getEnd()));
  }
  return dedent(src.slice(fn.getStart(), fn.getEnd()).replace(/^export\s+/, ""));
}

const reader = exampleReader(join(root, "src"));
const pages = {};
const shown = new Set();
for (const file of readdirSync(demosDir).filter((f) => f.endsWith(".tsx") && !f.startsWith("_"))) {
  const slug = file.replace(/\.tsx$/, "");
  const at = join(demosDir, file);
  const src = readFileSync(at, "utf8");
  const sf = ts.createSourceFile(file, src, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const data = { meta: {}, examples: [], kinds: [], conditions: [] };
  const fns = {};
  for (const st of sf.statements) {
    if (ts.isImportDeclaration(st) && st.moduleSpecifier.text.startsWith("@logicplanes/kaeso-ui"))
      for (const name of st.importClause?.namedBindings?.elements ?? []) shown.add((name.propertyName ?? name.name).text);
    if (!st.modifiers?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword)) continue;
    if (ts.isVariableStatement(st)) {
      for (const d of st.declarationList.declarations)
        if (d.name.getText() in data) data[d.name.getText()] = literal(d.initializer, `${file}: ${d.name.getText()}`);
    } else if (ts.isFunctionDeclaration(st) && st.name) fns[st.name.text] = st;
  }
  const { meta, examples, kinds, conditions } = data;
  if (!meta.title) throw new Error(`${file}: export const meta = { title, description, … } is required`);
  for (const cell of [...examples, ...kinds, ...conditions])
    if (!fns[cell.fn]) throw new Error(`${file}: "${cell.title ?? cell.name}" names missing function ${cell.fn}`);
  const declared = (name) => reader.moduleAt(at).declarations.get(name);
  const advice = (word) => Object.keys(fns).filter((n) => new RegExp(`^${word}[A-Z]`).test(n));
  const named = (names) => names.map((fn) => ({ fn, code: codeOf(fns[fn], src) }));
  const snippets = Object.fromEntries(examples.map((ex) => [ex.id, codeOf(fns[ex.fn], src)]));
  const names = meta.import ?? meta.title.replace(/\s+/g, "");
  for (const name of names.split(",")) shown.add(name.trim());
  const importLine = `import { ${names} } from "@logicplanes/kaeso-ui${meta.barrel === false ? `/${meta.entry ?? slug}` : ""}";`;
  const shared = reader.needs(at, [...examples.map((ex) => ex.fn), ...advice("Do"), ...advice("Dont")].map(declared));
  const uses = [importLines(shared.imports).join("\n"), ...shared.parts].filter(Boolean).join("\n\n");
  pages[slug] = {
    slug,
    ...meta,
    names,
    importLine,
    uses: uses === importLine ? "" : uses,
    snippets,
    whole: Object.fromEntries(
      examples.map((ex) => {
        const { imports, parts } = reader.needs(at, [declared(ex.fn)]);
        return [ex.id, [importLines(imports).join("\n"), ...parts, snippets[ex.id].replace(/^function /, "export function ")].filter(Boolean).join("\n\n")];
      }),
    ),
    examples,
    kinds,
    conditions,
    dos: named(advice("Do")),
    donts: named(advice("Dont")),
    hasStates: "States" in fns,
  };
}
const all = Object.values(pages);

const unseen = JSON.parse(readFileSync(registry, "utf8"))
  .components.flatMap(({ entry, components }) => components.map((c) => ({ entry, ...c })))
  .filter((c) => !c.file.startsWith("@logicplanes/taso/") && !shown.has(c.name.split(".")[0]) && !c.description?.startsWith("Deprecated: "))
  .map((c) => `${c.entry}: ${c.name}`);
if (unseen.length) {
  writeSync(2, `workbench: ${unseen.length} of Kaeso's own components on no page; show them in src/demos:\n  ${unseen.join("\n  ")}\n`);
  process.exit(1);
}

const withoutVariants = pagesWithoutVariants(
  all.map((page) => ({
    file: `src/demos/${page.slug}.tsx`,
    entry: page.entry ?? page.slug,
    component: page.names.split(",")[0].trim(),
    ...(page.variants ? { variants: page.variants } : {}),
  })),
  JSON.parse(readFileSync(registry, "utf8")).components,
);
if (withoutVariants.length) {
  writeSync(2, `workbench: ${withoutVariants.length} pages without variants:\n  ${withoutVariants.join("\n  ")}\n`);
  process.exit(1);
}

const cell = ({ name, says, fn, wide }) => ({ name, ...(says ? { says } : {}), fn, ...(wide ? { wide } : {}) });
writeFileSync(
  join(genDir, "demos.json"),
  `${JSON.stringify(
    Object.fromEntries(
      all.map(({ slug, title, description = "", moved, examples, kinds, conditions, hasStates }) => [
        slug,
        {
          slug,
          title,
          description,
          part: Boolean(moved) || examples.length === 0,
          examples: examples.map(({ id, title: name, description: says, fn, minHeight }) => ({
            id,
            title: name,
            ...(says ? { description: says } : {}),
            fn,
            ...(minHeight ? { minHeight } : {}),
          })),
          kinds: kinds.map(cell),
          conditions: conditions.map(cell),
          hasStates,
        },
      ]),
    ),
    null,
    2,
  )}\n`,
);

// Every example and import line as the guide shows it, for the type check: what a reader copies has to compile by itself.
const shownDir = join(genDir, "shown");
const islandsDir = join(genDir, "islands");
for (const dir of [shownDir, islandsDir, pagesDir]) {
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
}
for (const page of all) {
  for (const [id, code] of Object.entries(page.whole)) writeFileSync(join(shownDir, `${page.slug}.${id}.tsx`), `${code}\n`);
  writeFileSync(join(shownDir, `${page.slug}.import.ts`), `${page.importLine}\n\nexport default [${page.names}];\n`);
}

const front = (layout, slug, D, more = "") =>
  `---\nimport ${layout} from "~/layouts/${layout}.astro";\n${more}import * as ${D} from "~/generated/islands/${slug}";\nimport { demos } from "~/lib/demos";\n\nconst page = demos["${slug}"]!;\n---\n\n`;
const PREVIEW = `import Preview from "~/components/Preview.astro";\n`;
for (const page of all) {
  const { slug, examples, kinds, conditions } = page;
  const D = `D${slug.replace(/-([a-z])/g, (_, c) => c.toUpperCase()).replace(/^[a-z]/, (c) => c.toUpperCase())}`;
  const fns = [...new Set([...examples, ...kinds, ...conditions].map((e) => e.fn).concat(page.hasStates ? ["States"] : []))];
  writeFileSync(
    join(islandsDir, `${slug}.tsx`),
    `import { PortalContainer, TooltipProvider } from "@logicplanes/kaeso-ui";\nimport * as D from "~/demos/${slug}";\n\n${fns.map((n) => `export function ${n}() {\n  return (\n    <TooltipProvider>\n      <PortalContainer>\n        <D.${n} />\n      </PortalContainer>\n    </TooltipProvider>\n  );\n}`).join("\n\n")}\n`,
  );
  const preview = (ex, i, slot = "") => `  <Preview${slot} example={page.examples[${i}]!}>\n    <${D}.${ex.fn} client:visible />\n  </Preview>`;
  const cells = (name) =>
    page[name].length
      ? `\n  <Fragment slot="${name}">\n${page[name].map((c, i) => `    <Specimen cell={page.${name}[${i}]!}>\n      <${D}.${c.fn} client:visible />\n    </Specimen>`).join("\n")}\n  </Fragment>`
      : "";
  if (examples.length && !page.moved)
    writeFileSync(
      join(pagesDir, `${slug}.astro`),
      `${front("ComponentPage", slug, D, `${PREVIEW}${kinds.length || conditions.length ? `import Specimen from "~/components/Specimen.astro";\n` : ""}`)}<ComponentPage page={page}>\n${preview(examples[0], 0, ' slot="primary"')}${cells("kinds")}${cells("conditions")}${
        examples.length > 1
          ? `\n${examples
              .slice(1)
              .map((ex, i) => preview(ex, i + 1, ' slot="examples"'))
              .join("\n")}`
          : ""
      }\n</ComponentPage>\n`,
    );
  if (!examples.length && !page.hasStates) continue;
  mkdirSync(join(pagesDir, slug), { recursive: true });
  if (examples.length)
    writeFileSync(
      join(pagesDir, slug, "examples.astro"),
      `${front("ExamplesPage", slug, D, PREVIEW)}<ExamplesPage page={page}>\n${examples.map((ex, i) => preview(ex, i)).join("\n")}\n</ExamplesPage>\n`,
    );
  if (page.hasStates)
    writeFileSync(
      join(pagesDir, slug, "states.astro"),
      `${front("StatesPage", slug, D)}<StatesPage page={page}>\n  <${D}.States slot="light" client:load />\n  <${D}.States slot="dark" client:load />\n</StatesPage>\n`,
    );
}

const { version, dependencies } = JSON.parse(readFileSync(join(ui, "package.json"), "utf8"));
// A page that sends its reader to a general component names it as Taso does.
const titleOf = (slug) => pages[slug]?.title ?? (slug === "otp-input" ? "OTPInput" : slug.replace(/(?:^|-)([a-z])/g, (_, c) => c.toUpperCase()));
const guide = [
  "# @logicplanes/kaeso-ui component guides",
  "",
  `Version ${version}. Generated from the workbench's demo modules (apps/workbench/src/demos); do not edit. For each of Kaeso's own components: what it is for, its import, keyboard, accessibility, do and don't, and every example's code. The general components come from Taso ${dependencies["@logicplanes/taso"]}; their guides are in that package's \`ai/component-guides.md\` and at https://taso-ui.com/llms.txt, and every one of them is imported from here as well. Props and variants: \`component-registry.md\`.`,
  "",
];
const fence = (code) => ["```tsx", code, "```", ""];
const words = (fn, word) =>
  fn
    .slice(word.length)
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .toLowerCase();
for (const page of all.sort((a, b) => a.title.localeCompare(b.title))) {
  guide.push(`## ${page.title}`, "", ...(page.moved ? [page.moved.says, ""] : []), page.description ?? "", "", `\`${page.importLine}\``, "");
  if (page.instead?.length) guide.push("### When to use another", "", ...page.instead.map((x) => `- ${x.when}: ${titleOf(x.use)}`), "");
  if (page.kinds.length) guide.push("### Kinds", "", ...page.kinds.map((k) => `- **${k.name}**${k.says ? `: ${k.says}` : ""}`), "");
  if (page.keyboard?.length) guide.push("### Keyboard", "", "| Key | Action |", "|---|---|", ...page.keyboard.map(([k, a]) => `| ${k} | ${a} |`), "");
  if (page.a11y?.length) guide.push("### Accessibility", "", ...page.a11y.map((n) => `- ${n}`), "");
  if (page.dos.length || page.donts.length)
    guide.push(
      "### Do and don't",
      "",
      ...page.dos.flatMap((d) => [`Do (${words(d.fn, "Do")}):`, "", ...fence(d.code)]),
      ...page.donts.flatMap((d) => [`Don't (${words(d.fn, "Dont")}):`, "", ...fence(d.code)]),
    );
  if (page.examples.length) guide.push("### Examples", "", ...(page.uses ? ["What the examples below use:", "", ...fence(page.uses)] : []));
  for (const ex of page.examples) guide.push(`#### ${ex.title}`, "", ...(ex.description ? [ex.description, ""] : []), ...fence(page.snippets[ex.id]));
}
writeFileSync(join(ui, "ai/component-guides.md"), `${guide.join("\n").replace(/\n{3,}/g, "\n\n")}\n`);
console.log(`workbench: generated ${all.length} component pages`);
