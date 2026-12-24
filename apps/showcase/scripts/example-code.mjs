import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import ts from "typescript";

const FROM_PACKAGE = /^(?:react|react-dom|@logicplanes\/)/;
const isExport = (m) => m.kind === ts.SyntaxKind.ExportKeyword;

function readModule(file) {
  const src = readFileSync(file, "utf8");
  const sf = ts.createSourceFile(file, src, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const imports = new Map();
  const declarations = new Map();
  for (const st of sf.statements) {
    if (ts.isImportDeclaration(st)) {
      const from = st.moduleSpecifier.text;
      const clause = st.importClause;
      const typeOnly = Boolean(clause?.isTypeOnly);
      if (clause?.name) imports.set(clause.name.text, { from, kind: "default", type: typeOnly });
      const named = clause?.namedBindings;
      if (named && ts.isNamespaceImport(named)) imports.set(named.name.text, { from, kind: "namespace", type: typeOnly });
      else if (named)
        for (const e of named.elements)
          imports.set(e.name.text, { from, kind: "named", name: (e.propertyName ?? e.name).text, type: typeOnly || e.isTypeOnly });
    } else if (ts.isVariableStatement(st)) {
      for (const d of st.declarationList.declarations) for (const name of boundNames(d.name)) declarations.set(name, st);
    } else if (st.name && ts.isIdentifier(st.name)) declarations.set(st.name.text, st);
  }
  return { file, src, sf, imports, declarations };
}

function boundNames(name) {
  if (ts.isIdentifier(name)) return [name.text];
  return name.elements.flatMap((e) => (ts.isOmittedExpression(e) ? [] : boundNames(e.name)));
}

// The names a piece of code uses: those it takes from around it, and those it declares itself, at any depth.
function namesIn(node) {
  const used = new Set();
  const own = new Set();
  const visit = (n) => {
    if (ts.isIdentifier(n)) {
      const p = n.parent;
      const label =
        (ts.isPropertyAccessExpression(p) && p.name === n) ||
        (ts.isQualifiedName(p) && p.right === n) ||
        ((ts.isPropertyAssignment(p) || ts.isPropertySignature(p) || ts.isMethodDeclaration(p) || ts.isMethodSignature(p)) && p.name === n) ||
        ts.isJsxAttribute(p) ||
        (ts.isBindingElement(p) && p.propertyName === n) ||
        ts.isNamedTupleMember(p);
      const intrinsic = (ts.isJsxOpeningLikeElement(p) || ts.isJsxClosingElement(p)) && /^[a-z]/.test(n.text);
      if (!label && !intrinsic) used.add(n.text);
      return;
    }
    if (ts.isVariableDeclaration(n) || ts.isParameter(n) || ts.isBindingElement(n)) for (const name of boundNames(n.name)) own.add(name);
    if ((ts.isFunctionDeclaration(n) || ts.isTypeParameterDeclaration(n)) && n.name) own.add(n.name.text);
    ts.forEachChild(n, visit);
  };
  visit(node);
  return { free: [...used].filter((name) => !own.has(name)), own };
}

/** Reads demo modules and writes an example with everything it uses: its imports, then the data and parts it is made of. */
export function exampleReader(srcDir) {
  const modules = new Map();
  const moduleAt = (file) => {
    if (!modules.has(file)) modules.set(file, readModule(file));
    return modules.get(file);
  };
  const resolve = (from, specifier) => {
    if (specifier.startsWith("~/lib/")) throw new Error(`${from}: ${specifier} is the showcase's own; an example's data belongs in src/fixtures`);
    const base = specifier.startsWith("~/") ? join(srcDir, specifier.slice(2)) : join(dirname(from), specifier);
    const found = [`${base}.tsx`, `${base}.ts`].find((f) => existsSync(f));
    if (!found) throw new Error(`${from}: ${specifier} is no file an example can use`);
    return found;
  };

  function gather(file, nodes) {
    const imports = new Map();
    const parts = new Map();
    const names = new Map();
    const take = (at, n) => {
      const module = moduleAt(at);
      const { free, own } = namesIn(n);
      for (const name of own)
        if ((module.declarations.has(name) && module.declarations.get(name) !== n) || module.imports.has(name))
          throw new Error(`${at}: ${name} is also a name of the file; rename one, so an example can tell them apart`);
      for (const name of free) {
        const declared = module.declarations.get(name);
        if (declared) {
          if (declared === n || nodes.includes(declared)) continue;
          add(module, name, declared);
          continue;
        }
        const imported = module.imports.get(name);
        if (!imported) continue;
        if (FROM_PACKAGE.test(imported.from)) {
          imports.set(`${imported.from}\0${name}`, { ...imported, local: name });
          continue;
        }
        const other = moduleAt(resolve(at, imported.from));
        const statement = other.declarations.get(imported.name);
        if (!statement || imported.name !== name) throw new Error(`${at}: ${name} from ${imported.from} can't stand in an example`);
        add(other, name, statement);
      }
    };
    const add = (module, name, statement) => {
      const known = names.get(name);
      if (known && known !== statement) throw new Error(`${file}: two different ${name} in one example`);
      names.set(name, statement);
      if (parts.has(statement)) return;
      parts.set(statement, module);
      take(module.file, statement);
    };
    for (const node of nodes) take(file, node);
    return { imports: [...imports.values()], parts };
  }

  const textOf = (module, st) => {
    const kept = st.modifiers?.find(isExport);
    const start = kept ? kept.getEnd() : st.getStart();
    return module.src.slice(start, st.getEnd()).trim();
  };

  return {
    moduleAt,
    /** What these declarations of a file use: its imports, and the other declarations as text, those of other files first. */
    needs(file, nodes) {
      const { imports, parts } = gather(file, nodes);
      const own = moduleAt(file);
      const order = [...parts].sort(([a, m], [b, n]) => (m === own) - (n === own) || m.file.localeCompare(n.file) || a.getStart() - b.getStart());
      return { imports, parts: order.map(([st, module]) => textOf(module, st)) };
    },
  };
}

export function importLines(imports) {
  const from = new Map();
  for (const i of imports) from.set(i.from, [...(from.get(i.from) ?? []), i]);
  const rank = (m) => (m.startsWith("react") ? 0 : 1);
  return [...from]
    .sort(([a], [b]) => rank(a) - rank(b) || a.localeCompare(b))
    .flatMap(([module, list]) => {
      const lines = [];
      for (const i of list.filter((x) => x.kind === "namespace")) lines.push(`import ${i.type ? "type " : ""}* as ${i.local} from "${module}";`);
      const named = list.filter((x) => x.kind === "named").sort((a, b) => a.type - b.type || a.local.localeCompare(b.local));
      const words = named.map((i) => `${i.type ? "type " : ""}${i.name === i.local ? i.local : `${i.name} as ${i.local}`}`);
      const main = list.find((x) => x.kind === "default");
      if (main || words.length)
        lines.push(`import ${[main?.local, words.length ? `{ ${words.join(", ")} }` : null].filter(Boolean).join(", ")} from "${module}";`);
      return lines;
    });
}

/** The library's names and entry points a guide's text mentions; `/bar` after an entry of the charts is one of them too. */
export function namedInGuide(text) {
  const said = [...text.replace(/<CodeView[\s\S]*?\/>/g, "").matchAll(/`([^`\n]+)`/g)].map(([, t]) => t);
  const names = new Set();
  const entries = new Set();
  let folder = null;
  for (const t of said) {
    if (/^@logicplanes\/kaeso-ui\/[\w/-]+$/.test(t)) {
      entries.add(t);
      folder = t.slice(0, t.lastIndexOf("/"));
    } else if (folder && /^\/[\w-]+$/.test(t)) entries.add(folder + t);
    else {
      const name = /^(?:use[A-Z]\w*|[A-Z][a-z]\w*)(?=$|\(|\.)/.exec(t)?.[0] ?? (t === "icons" ? t : null);
      if (name) names.add(name);
    }
  }
  return { names: [...names].sort(), entries: [...entries].sort() };
}
