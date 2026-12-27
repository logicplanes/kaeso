import { readdirSync, readFileSync, writeFileSync, writeSync, mkdirSync, rmSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
import ts from "typescript";
import { translationProblem } from "./translation-problems.mjs";
import { commitOf } from "./source-ref.mjs";
import { exampleReader, importLines, namedInGuide } from "./example-code.mjs";
import { guideSections } from "./guide-sections.mjs";
import { readIcons } from "./icon-list.mjs";
import { interfaceTexts } from "./interface-texts.mjs";
import { sourcePathOf, missingSources } from "./source-path.mjs";
import { buildSearchIndex, HIDDEN_PROPS } from "./search-index.mjs";
import { pagesWithoutVariants } from "../../../packages/ui/scripts/variant-exports.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const demosDir = join(root, "src/demos");
const genDir = join(root, "src/generated");
const localizedPagesDir = join(root, "src/pages/[...lang]/components");
mkdirSync(genDir, { recursive: true });

const registry = join(root, "../../packages/ui/ai/component-registry.json");
if (!existsSync(registry)) execFileSync("node", [join(root, "../../packages/ui/scripts/registry.mjs")], { stdio: "inherit" });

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

const families = JSON.parse(readFileSync(join(root, "src/lib/families.json"), "utf8"));
const reader = exampleReader(join(root, "src"));
const out = {};
const used = {};
const files = readdirSync(demosDir).filter((f) => f.endsWith(".tsx") && !f.startsWith("_"));
for (const file of files) {
  const slug = file.replace(/\.tsx$/, "");
  const src = readFileSync(join(demosDir, file), "utf8");
  const sf = ts.createSourceFile(file, src, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  let meta = {};
  let examples = [];
  let kinds = [];
  let conditions = [];
  const fns = {};
  const exportsList = [];
  for (const st of sf.statements) {
    const exported = st.modifiers?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword);
    if (!exported) continue;
    if (ts.isVariableStatement(st)) {
      for (const d of st.declarationList.declarations) {
        const name = d.name.getText();
        const data = ["meta", "examples", "kinds", "conditions"].includes(name);
        if (data && !d.initializer) throw new Error(`${file}: ${name} has no value`);
        if (name === "meta") meta = literal(d.initializer, `${file}: meta`);
        else if (name === "kinds") kinds = literal(d.initializer, `${file}: kinds`);
        else if (name === "conditions") conditions = literal(d.initializer, `${file}: conditions`);
        else if (name === "examples") examples = literal(d.initializer, `${file}: examples`);
        else if (d.initializer && (ts.isArrowFunction(d.initializer) || ts.isFunctionExpression(d.initializer))) fns[name] = d.initializer;
      }
    } else if (ts.isFunctionDeclaration(st) && st.name) {
      fns[st.name.text] = st;
      exportsList.push(st.name.text);
    }
  }
  if (!meta?.title) throw new Error(`${file}: export const meta = { title, description, group, … } is required`);
  if (!meta.moved && !families.includes(meta.group)) throw new Error(`${file}: meta.group is one of ${families.join(", ")}`);
  for (const cell of [...kinds, ...conditions]) if (!fns[cell.fn]) throw new Error(`${file}: "${cell.name}" names missing function ${cell.fn}`);
  const shown = [];
  const snippets = {};
  for (const ex of examples) {
    if (!fns[ex.fn]) throw new Error(`${file}: example "${ex.id}" names missing function ${ex.fn}`);
    const at = join(demosDir, file);
    const node = reader.moduleAt(at).declarations.get(ex.fn);
    shown.push(node);
    snippets[ex.id] = codeOf(fns[ex.fn], src);
    const { imports, parts } = reader.needs(at, [node]);
    ex.code = [importLines(imports).join("\n"), ...parts, snippets[ex.id].replace(/^function /, "export function ")].filter(Boolean).join("\n\n");
  }
  const advice = exportsList.filter((n) => /^(?:Do|Dont)[A-Z]/.test(n)).map((n) => reader.moduleAt(join(demosDir, file)).declarations.get(n));
  used[slug] = { snippets, ...reader.needs(join(demosDir, file), [...shown, ...advice]) };
  const dos = exportsList.filter((n) => /^Do[A-Z]/.test(n)).map((n) => ({ fn: n, code: codeOf(fns[n], src) }));
  const donts = exportsList.filter((n) => /^Dont[A-Z]/.test(n)).map((n) => ({ fn: n, code: codeOf(fns[n], src) }));
  out[slug] = {
    slug,
    ...meta,
    examples,
    kinds,
    conditions,
    dos,
    donts,
    hasStates: exportsList.includes("States"),
  };
}
const home = (slug) => out[slug] && !out[slug].moved;
for (const page of Object.values(out)) {
  const to = [...(page.moved?.to ? [page.moved.to] : []), ...(page.instead ?? []).map((x) => x.use)];
  for (const slug of to) if (!home(slug)) throw new Error(`${page.slug}.tsx: leads to ${slug}, which is no page of its own`);
}
writeFileSync(join(genDir, "demos.json"), `${JSON.stringify(out, null, 2)}\n`);
writeFileSync(join(genDir, "titles.json"), `${JSON.stringify(Object.fromEntries(Object.entries(out).map(([slug, page]) => [slug, page.title])))}\n`);

const registryJson = JSON.parse(readFileSync(registry, "utf8"));
const norm = (t) => t.replace(/\s+/g, " ").trim();
const typeOf = (t) =>
  t
    .replace(/\s*\|\s*undefined\b/g, "")
    .replace(/\s+/g, " ")
    .trim();
// What a page's examples share; nothing when that is the import line the page shows already.
const sharedCode = ({ imports, parts }, importLine) => {
  const code = [importLines(imports).join("\n"), ...parts].filter(Boolean).join("\n\n");
  return code === importLine ? "" : code;
};
const docPages = {};
for (const [slug, page] of Object.entries(out)) {
  const entry = page.entry ?? slug;
  const names = page.import ?? page.title.replace(/\s+/g, "");
  const from = page.barrel === false ? `@logicplanes/kaeso-ui/${entry}` : "@logicplanes/kaeso-ui";
  const main = names.split(",")[0].trim();
  const own = registryJson.components.find((c) => c.entry === entry)?.components.find((c) => c.name === main);
  docPages[slug] = {
    source: sourcePathOf(slug, page, registryJson),
    uses: sharedCode(used[slug], `import { ${names} } from "${from}";`),
    snippets: used[slug].snippets,
    importLine: `import { ${names} } from "${from}";`,
    props: (page.moved ? [] : (own?.props ?? []))
      .filter((p) => !HIDDEN_PROPS.has(p.name) && !p.deprecated)
      .map((p) => ({ name: p.name, type: typeOf(p.type), default: p.default, description: norm(p.description) }))
      .sort((a, b) => a.name.localeCompare(b.name)),
  };
}
const unsourced = missingSources(Object.fromEntries(Object.entries(docPages).map(([slug, d]) => [slug, d.source])), (path) =>
  existsSync(join(root, "../..", path)),
);
if (unsourced.length) {
  writeSync(2, `docs: ${unsourced.length} pages' View source names nothing in the checkout:\n  ${unsourced.join("\n  ")}\n`);
  process.exit(1);
}
writeFileSync(join(genDir, "doc-pages.json"), `${JSON.stringify(docPages, null, 2)}\n`);
const commit = commitOf(root);
// Without a commit, View source falls back to the release tag, which a pre-release build's new components aren't in.
if (!commit) writeSync(2, "docs: no git checkout found; View source links to the release tag instead of the build's commit\n");
writeFileSync(join(genDir, "source.json"), `${JSON.stringify({ commit })}\n`);

const { index: search, missing: unindexed } = buildSearchIndex(
  Object.values(out).map((page) => ({ ...page, examples: page.examples.map((ex) => ({ ...ex, code: used[page.slug].snippets[ex.id] })) })),
  registryJson,
);
if (unindexed.length) {
  writeSync(
    2,
    `docs: ${unindexed.length} components no page's search holds; import them on a page or name a page after their entry:\n  ${unindexed.join("\n  ")}\n`,
  );
  process.exit(1);
}
writeFileSync(join(genDir, "search.json"), `${JSON.stringify(search)}\n`);

const { icons: iconList, missing: unexplained, from: meaningsFile } = readIcons(root);
if (unexplained.length) {
  writeSync(2, `docs: ${unexplained.length} icons without a word on what they mean; say it in ${meaningsFile}:\n  ${unexplained.join("\n  ")}\n`);
  process.exit(1);
}
writeFileSync(join(genDir, "icons.json"), `${JSON.stringify(iconList)}\n`);
for (const lang of ["en", "de", "zh-CN"]) writeFileSync(join(genDir, `guides.${lang}.json`), `${JSON.stringify(guideSections(root, lang))}\n`);

const withoutVariants = pagesWithoutVariants(
  Object.values(out).map((page) => ({
    file: `src/demos/${page.slug}.tsx`,
    entry: page.entry ?? page.slug,
    component: (page.import ?? page.title.replace(/\s+/g, "")).split(",")[0].trim(),
    ...(page.variants ? { variants: page.variants } : {}),
  })),
  registryJson.components,
);
if (withoutVariants.length) {
  writeSync(2, `docs: ${withoutVariants.length} pages without variants:\n  ${withoutVariants.join("\n  ")}\n`);
  process.exit(1);
}

// Every example and import line as the site shows it, for the type check: what a reader copies has to compile by itself.
const shownDir = join(genDir, "shown");
rmSync(shownDir, { recursive: true, force: true });
mkdirSync(shownDir, { recursive: true });
for (const [slug, page] of Object.entries(out)) {
  for (const ex of page.examples) writeFileSync(join(shownDir, `${slug}.${ex.id}.tsx`), `${ex.code}\n`);
  const names = docPages[slug].importLine.match(/\{ (.*) \}/)[1];
  writeFileSync(join(shownDir, `${slug}.import.ts`), `${docPages[slug].importLine}\n\nexport default [${names}];\n`);
}

// What the guides' text names; their code is in src/guides/code, which the type check reads itself.
const guideProblems = [];
for (const guide of ["installation", "theming"])
  for (const file of readdirSync(join(root, "src/guides", guide))) {
    const text = readFileSync(join(root, "src/guides", guide, file), "utf8");
    const lang = file.replace(/\.mdx$/, "");
    const problem = lang === "en" ? null : translationProblem(lang, "", text);
    if (problem) guideProblems.push(`${guide}/${file}: ${problem}`);
    const { names, entries } = namedInGuide(text);
    writeFileSync(
      join(shownDir, `guide-${guide}.${lang}.ts`),
      `import { ${names.join(", ")} } from "@logicplanes/kaeso-ui";\n${entries.map((e, i) => `import * as entry${i} from "${e}";\n`).join("")}\nexport default [${[...names, ...entries.map((_, i) => `entry${i}`)].join(", ")}];\n`,
    );
  }
if (guideProblems.length) {
  writeSync(2, `docs: guides with a problem:\n  ${guideProblems.join("\n  ")}\n`);
  process.exit(1);
}

const wrapDir = join(genDir, "islands");
rmSync(wrapDir, { recursive: true, force: true });
mkdirSync(wrapDir, { recursive: true });
for (const [slug, page] of Object.entries(out)) {
  const names = [...new Set([...page.examples, ...page.kinds, ...page.conditions].map((e) => e.fn).concat(page.hasStates ? ["States"] : []))];
  writeFileSync(
    join(wrapDir, `${slug}.tsx`),
    `import { PortalContainer, TooltipProvider } from "@logicplanes/kaeso-ui";\nimport { DocsLocale } from "~/lib/locale";\nimport * as D from "~/demos/${slug}";\n\n${names.map((n) => `export function ${n}() {\n  return (\n    <DocsLocale>\n      <TooltipProvider>\n        <PortalContainer>\n          <D.${n} />\n        </PortalContainer>\n      </TooltipProvider>\n    </DocsLocale>\n  );\n}`).join("\n\n")}\n`,
  );
}

rmSync(localizedPagesDir, { recursive: true, force: true });
mkdirSync(localizedPagesDir, { recursive: true });
const ident = (s) => s.replace(/-([a-z])/g, (_, c) => c.toUpperCase()).replace(/^[a-z]/, (c) => c.toUpperCase());
for (const [slug, page] of Object.entries(out)) {
  const D = `D${ident(slug)}`;
  const first = page.examples[0];
  if (!first && !page.moved) throw new Error(`${slug}.tsx: a page needs an example`);
  const cells = (name) =>
    page[name].length
      ? `\n  <Fragment slot="${name}">\n${page[name].map((c, i) => `    <Specimen cell={page.${name}[${i}]}>\n      <${D}.${c.fn} client:visible />\n    </Specimen>`).join("\n")}\n  </Fragment>`
      : "";
  const rest =
    page.examples.length > 1
      ? `\n  <Fragment slot="examples">\n${page.examples
          .slice(1)
          .map((ex, i) => `    <Preview example={page.examples[${i + 1}]} heading level={3}>\n      <${D}.${ex.fn} client:visible />\n    </Preview>`)
          .join("\n")}\n  </Fragment>`
      : "";
  const previews = first
    ? `  <Preview slot="primary" example={page.examples[0]}>\n    <${D}.${first.fn} client:visible />\n  </Preview>${cells("kinds")}${cells("conditions")}${rest}`
    : "";
  writeFileSync(
    join(localizedPagesDir, `${slug}.astro`),
    page.moved
      ? `---
import MovedPage from "~/layouts/MovedPage.astro";
import { demos } from "~/lib/demos";
import { prepareDocsPage } from "~/lib/locale";
import { languagePaths } from "~/lib/languages";

export const getStaticPaths = languagePaths;
await prepareDocsPage(Astro.params.lang);
---

<MovedPage page={demos["${slug}"]} />
`
      : `---
import DocPage from "~/layouts/DocPage.astro";
import Preview from "~/components/Preview.astro";${page.kinds.length || page.conditions.length ? `\nimport Specimen from "~/components/Specimen.astro";` : ""}
import * as ${D} from "~/generated/islands/${slug}";
import { demos, docPages } from "~/lib/demos";
import { prepareDocsPage } from "~/lib/locale";
import { languagePaths } from "~/lib/languages";

export const getStaticPaths = languagePaths;
await prepareDocsPage(Astro.params.lang);
const page = demos["${slug}"];
const doc = docPages["${slug}"];
---

<DocPage page={page} doc={doc}>
${previews}
</DocPage>
`,
  );
  if (!first) continue;
  mkdirSync(join(localizedPagesDir, slug), { recursive: true });
  writeFileSync(
    join(localizedPagesDir, slug, "examples.astro"),
    `---
import ExamplesPage from "~/layouts/ExamplesPage.astro";
import Preview from "~/components/Preview.astro";
import * as ${D} from "~/generated/islands/${slug}";
import { demos } from "~/lib/demos";
import { prepareDocsPage } from "~/lib/locale";
import { languagePaths } from "~/lib/languages";

export const getStaticPaths = languagePaths;
await prepareDocsPage(Astro.params.lang);
const page = demos["${slug}"];
---

<ExamplesPage page={page}>
${page.examples.map((ex, i) => `  <Preview example={page.examples[${i}]} heading>\n    <${D}.${ex.fn} client:visible />\n  </Preview>`).join("\n")}
</ExamplesPage>
`,
  );
  if (page.hasStates) {
    writeFileSync(
      join(localizedPagesDir, slug, "states.astro"),
      `---
import StatesPage from "~/layouts/StatesPage.astro";
import * as ${D} from "~/generated/islands/${slug}";
import { demos } from "~/lib/demos";
import { prepareDocsPage } from "~/lib/locale";
import { languagePaths } from "~/lib/languages";

export const getStaticPaths = languagePaths;
await prepareDocsPage(Astro.params.lang);
const page = demos["${slug}"];
---

<StatesPage page={page}>
  <${D}.States slot="light" client:load />
  <${D}.States slot="dark" client:load />
</StatesPage>
`,
    );
  }
}
const pkg = JSON.parse(readFileSync(join(root, "../../packages/ui/package.json"), "utf8"));
const guide = [
  "# @logicplanes/kaeso-ui component guides",
  "",
  `Version ${pkg.version}. Generated from the showcase's demo modules (apps/showcase/src/demos); do not edit. For each component: what it is for, its import, keyboard, accessibility, do and don't, and every example's code. Props and variants: \`component-registry.md\`.`,
  "",
];
const fence = (code) => ["```tsx", code, "```", ""];
for (const page of Object.values(out).sort((a, b) => a.title.localeCompare(b.title))) {
  guide.push(`## ${page.title}`, "", ...(page.moved ? [page.moved.says, ""] : []), page.description ?? "", "", `\`${docPages[page.slug].importLine}\``, "");
  if (page.instead?.length) guide.push("### When to use another", "", ...page.instead.map((x) => `- ${x.when}: ${out[x.use].title}`), "");
  if (page.kinds.length) guide.push("### Kinds", "", ...page.kinds.map((k) => `- **${k.name}**${k.says ? `: ${k.says}` : ""}`), "");
  if (page.keyboard?.length) guide.push("### Keyboard", "", "| Key | Action |", "|---|---|", ...page.keyboard.map(([k, a]) => `| ${k} | ${a} |`), "");
  if (page.a11y?.length) guide.push("### Accessibility", "", ...page.a11y.map((n) => `- ${n}`), "");
  if (page.dos.length || page.donts.length) {
    guide.push("### Do and don't", "");
    for (const d of page.dos)
      guide.push(
        `Do (${d.fn
          .replace(/^Do/, "")
          .replace(/([a-z])([A-Z])/g, "$1 $2")
          .toLowerCase()}):`,
        "",
        ...fence(d.code),
      );
    for (const d of page.donts)
      guide.push(
        `Don't (${d.fn
          .replace(/^Dont/, "")
          .replace(/([a-z])([A-Z])/g, "$1 $2")
          .toLowerCase()}):`,
        "",
        ...fence(d.code),
      );
  }
  const { uses, snippets } = docPages[page.slug];
  if (page.examples.length) guide.push("### Examples", "", ...(uses ? ["What the examples below use:", "", ...fence(uses)] : []));
  for (const ex of page.examples) guide.push(`#### ${ex.title}`, "", ...(ex.description ? [ex.description, ""] : []), ...fence(snippets[ex.id]));
}
writeFileSync(join(root, "../../packages/ui/ai/component-guides.md"), `${guide.join("\n").replace(/\n{3,}/g, "\n\n")}\n`);
// The texts the pages' interactive parts show; the search alone loads the whole dictionary, when it opens.
const interfaceKeys = readdirSync(join(root, "src/components"))
  .filter((f) => f.endsWith(".tsx"))
  .flatMap((f) => interfaceTexts(readFileSync(join(root, "src/components", f), "utf8")));
mkdirSync(join(genDir, "interface"), { recursive: true });

const shown = new Set();
for (const page of Object.values(out)) {
  if (page.moved) shown.add(norm(page.moved.says));
  else shown.add(norm(page.description ?? ""));
  for (const x of page.instead ?? []) shown.add(norm(x.when));
  for (const cell of [...page.kinds, ...page.conditions]) for (const text of [cell.name, cell.says]) if (text) shown.add(norm(text));
  for (const ex of page.examples) {
    shown.add(norm(ex.title));
    if (ex.description) shown.add(norm(ex.description));
  }
  for (const p of docPages[page.slug].props) shown.add(p.description);
}
for (const icon of iconList) for (const text of [icon.group, icon.says, icon.where]) if (text) shown.add(text);
const untranslated = [];
for (const lang of ["de", "zh-CN"]) {
  const dict = JSON.parse(readFileSync(join(root, `src/i18n/${lang}.json`), "utf8"));
  writeFileSync(
    join(genDir, "interface", `${lang}.json`),
    `${JSON.stringify(Object.fromEntries(interfaceKeys.filter((key) => key in dict).map((key) => [key, dict[key]])))}\n`,
  );
  for (const key of shown) {
    const problem = key ? translationProblem(lang, key, dict[key]) : null;
    if (problem) untranslated.push(`${lang}: ${problem}: ${key}`);
  }
}
if (untranslated.length) {
  writeSync(2, `docs: ${untranslated.length} texts without a proper translation in src/i18n:\n  ${untranslated.join("\n  ")}\n`);
  process.exit(1);
}
console.log(`docs: generated ${Object.keys(out).length} component pages`);
