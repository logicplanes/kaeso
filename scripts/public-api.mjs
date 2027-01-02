#!/usr/bin/env node
// What a release would take away from an app that uses the public npm packages, compared with the newest one on npm:
//
//   pnpm build:packages && node scripts/public-api.mjs [published version] [--all]
//
// Fails on what stops such an app from compiling or working: something removed, newly required, or taking less than before.
// A patch release may do none of it. What the next minor release may take stands in public-api-accepted.json with its reason.
// --all also prints what a person has to judge (other defaults, meanings, looks) and what is new.
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, symlinkSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { basename, dirname, join, relative } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const REGISTRY = "ai/component-registry.json";
const read = (file) => readFileSync(file, "utf8");
const pkgOf = (dir) => JSON.parse(read(join(dir, "package.json")));

/**
 * Compares packages on disk, each as `{ old, now }` folders by its name, with the TypeScript handed in.
 * A finding's level is breaking (an app stops compiling or working), look (a person has to judge) or info.
 */
export async function compare(sides, ts) {
  const findings = [];
  const said = new Set();
  const say = (level, name, kind, what, before = "", now = "") => {
    const finding = { level, package: name, kind, what, before: String(before), now: String(now) };
    const key = JSON.stringify(finding);
    if (!said.has(key)) findings.push(finding);
    said.add(key);
  };

  // ---- package.json
  /** Every import path a package's `exports` answers, with its files: a pattern gives one path for each file on disk. */
  function entries(dir) {
    const found = new Map();
    const rules = Object.entries(pkgOf(dir).exports);
    // Node takes the most exact pattern, so ./charts/* wins over ./*.
    rules.sort((a, b) => a[0].length - b[0].length);
    for (const [path, target] of rules) {
      const main = typeof target === "string" ? target : target.import;
      const types = typeof target === "string" ? undefined : target.types;
      if (!path.includes("*")) {
        found.set(path, { file: join(dir, main), types: types && join(dir, types) });
        continue;
      }
      const [before, after, more] = main.split("*");
      if (more !== undefined) throw new Error(`${path} in ${dir}/package.json has a file pattern with more than one *, which this script can't list`);
      const folder = join(dir, dirname(`${before}x`));
      if (!existsSync(folder)) continue;
      for (const f of readdirSync(folder)) {
        if (!f.endsWith(basename(after)) || !statSync(join(folder, f)).isFile()) continue;
        const star = f.slice(0, -after.length);
        const t =
          types &&
          join(
            dir,
            types.replaceAll("*", () => star),
          );
        found.set(
          path.replaceAll("*", () => star),
          { file: join(folder, f), types: t && existsSync(t) ? t : undefined },
        );
      }
    }
    return found;
  }
  for (const [name, { old, now }] of Object.entries(sides)) {
    const a = pkgOf(old);
    const b = pkgOf(now);
    for (const path of Object.keys(a.exports))
      if (!(path in b.exports)) say("breaking", name, "exports", `the path ${path}`, JSON.stringify(a.exports[path]), "gone");
    for (const path of Object.keys(b.exports)) if (!(path in a.exports)) say("info", name, "exports", `the path ${path}`, "", "new");
    const before = entries(old);
    const after = entries(now);
    for (const [path, e] of before) {
      if (!after.has(path)) say("breaking", name, "import path", `${name}${path.slice(1)}`, "there", "gone");
      else if (!existsSync(after.get(path).file)) say("breaking", name, "import path", `${name}${path.slice(1)}`, "there", "its file is missing");
      else if (e.types && !after.get(path).types) say("breaking", name, "import path", `${name}${path.slice(1)}`, "with types", "without types");
    }
    for (const path of after.keys()) if (!before.has(path)) say("info", name, "import path", `${name}${path.slice(1)}`, "", "new");
    for (const field of ["type", "main", "module", "types", "sideEffects", "engines", "peerDependencies", "peerDependenciesMeta", "bin"]) {
      const [x, y] = [JSON.stringify(a[field]), JSON.stringify(b[field])];
      if (x !== y) say(["engines", "peerDependencies"].includes(field) ? "breaking" : "look", name, "package.json", field, x, y);
    }
    const deps = (p) => p.dependencies ?? {};
    for (const d of new Set([...Object.keys(deps(a)), ...Object.keys(deps(b))])) {
      if (d in sides || deps(a)[d] === deps(b)[d]) continue;
      say("info", name, "dependency", d, deps(a)[d] ?? "", deps(b)[d] ?? "gone");
    }
  }

  // ---- types
  const program = (() => {
    const roots = [];
    for (const { old, now } of Object.values(sides)) for (const dir of [old, now]) for (const e of entries(dir).values()) if (e.types) roots.push(e.types);
    return ts.createProgram(roots, {
      target: ts.ScriptTarget.ES2022,
      module: ts.ModuleKind.ESNext,
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      lib: ["lib.es2023.d.ts", "lib.dom.d.ts", "lib.dom.iterable.d.ts"],
      jsx: ts.JsxEmit.ReactJSX,
      strict: true,
      exactOptionalPropertyTypes: false,
      skipLibCheck: true,
      noEmit: true,
      types: [],
    });
  })();
  const checker = program.getTypeChecker();
  const text = (t) =>
    checker
      .typeToString(t, undefined, ts.TypeFormatFlags.NoTruncation | ts.TypeFormatFlags.UseAliasDefinedOutsideCurrentScope)
      .replace(/import\("[^"]*"\)\./g, "");
  const short = (s) => (s.length > 260 ? `${s.slice(0, 257)}…` : s);
  const resolved = (s) => (s.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(s) : s);
  const typeOf = (s) => checker.getTypeOfSymbol(s);
  const parts = (t) => (t.isUnion() ? t.types.filter((x) => !(x.flags & (ts.TypeFlags.Undefined | ts.TypeFlags.Null))) : [t]);
  const optional = (s) => Boolean(s.flags & ts.SymbolFlags.Optional);
  const fits = (from, to) => checker.isTypeAssignableTo(from, to);
  /** A type parameter belongs to its own declaration, so two of them never fit; their text says whether they are the same. */
  const same = (a, b) => text(a) === text(b);
  const deprecated = (s) => s.getJsDocTags(checker).find((t) => t.name === "deprecated");
  const noteOf = (tag) => ts.displayPartsToString(tag.text);

  /** The properties of a type, over every member of a union: one that some members lack counts as optional. */
  function properties(t) {
    const members = parts(checker.getApparentType(t));
    const all = new Map();
    for (const m of members)
      for (const p of checker.getPropertiesOfType(m)) {
        const had = all.get(p.name);
        if (had) had.push(p);
        else all.set(p.name, [p]);
      }
    return new Map(
      [...all].map(([name, list]) => [
        name,
        { symbols: list, optional: list.length < members.length || list.some(optional), types: list.map((p) => checker.getTypeOfSymbol(p)) },
      ]),
    );
  }
  const allText = (p) => [...new Set(p.types.map(text))].join(" | ");
  const takes = (from, to) =>
    from.types.every((f) => to.types.some((t) => fits(f, t)) || parts(f).every((x) => to.types.some((t) => fits(x, t)))) || allText(from) === allText(to);

  /** What an app hands in: everything it could write before has to be allowed still. */
  function comparePassedIn(name, kind, where, before, now) {
    const [a, b] = [properties(before), properties(now)];
    let said = false;
    for (const [prop, p] of a) {
      const q = b.get(prop);
      if (!q) {
        say("breaking", name, kind, `${where}: \`${prop}\` removed`, short(allText(p)), "gone");
        said = true;
        continue;
      }
      if (p.optional && !q.optional) {
        say("breaking", name, kind, `${where}: \`${prop}\` is required now`, "optional", "required");
        said = true;
      }
      if (!takes(p, q)) {
        say("breaking", name, kind, `${where}: \`${prop}\` takes less or something else`, short(allText(p)), short(allText(q)));
        said = true;
      }
      const [d, e] = [p.symbols.map(deprecated).find(Boolean), q.symbols.map(deprecated).find(Boolean)];
      if (e && !d) say("info", name, "deprecated", `${where}: \`${prop}\``, "", noteOf(e));
    }
    for (const [prop, q] of b) {
      if (a.has(prop)) continue;
      say(q.optional ? "info" : "breaking", name, kind, `${where}: \`${prop}\` ${q.optional ? "new" : "new and required"}`, "", short(allText(q)));
      if (!q.optional) said = true;
    }
    if (!said && !same(before, now) && !fits(before, now))
      say("look", name, kind, `${where}: a combination of props that was allowed may not be`, short(text(before)), short(text(now)));
  }
  /** What an app gets: everything it could read before has to be there still. */
  function compareGiven(name, kind, where, before, now, depth = 0) {
    if (same(before, now) || fits(now, before)) {
      // Fitting says nothing about a member that was optional or `any`; the names still have to be there.
      for (const [prop] of properties(before))
        if (!checker.getPropertyOfType(checker.getApparentType(now), prop) && !properties(now).has(prop))
          say("breaking", name, kind, `${where}.${prop} removed`, "", "gone");
      return;
    }
    if (checker.isArrayLikeType(before)) return say("look", name, kind, `${where}: the list holds something else`, short(text(before)), short(text(now)));
    const [a, b] = [properties(before), properties(now)];
    if (depth < 4 && a.size && !before.getCallSignatures().length && !(before.flags & ts.TypeFlags.StringLike)) {
      for (const [prop, p] of a) {
        const q = b.get(prop);
        if (!q) say("breaking", name, kind, `${where}.${prop} removed`, short(allText(p)), "gone");
        else compareValue(name, `${where}.${prop}`, p.types[0], q.types[0], depth + 1, kind);
      }
      return;
    }
    say("look", name, kind, `${where}: gives something else`, short(text(before)), short(text(now)));
  }
  const isComponent = (where, t) => {
    const last = where.split(".").at(-1);
    const sig = t.getCallSignatures()[0];
    return /^[A-Z][A-Za-z0-9]*[a-z]/.test(last) && sig && sig.parameters.length <= 2;
  };
  function compareValue(name, where, before, now, depth = 0, kind = "value") {
    if (isComponent(where, before)) {
      if (!now.getCallSignatures().length)
        return say("breaking", name, "component", `${where} is no component any more`, short(text(before)), short(text(now)));
      const props = (t) =>
        t
          .getCallSignatures()
          .map((s) => s.parameters[0])
          .filter(Boolean)
          .map(typeOf)[0];
      const [p, q] = [props(before), props(now)];
      if (p && q) comparePassedIn(name, "prop", where, p, q);
      else if (!p && q && !fits(checker.getAnyType(), q)) say("look", name, "component", `${where} takes props now`, "", short(text(q)));
      // The parts of a compound component, such as Dialog.Title.
      const own = (t) =>
        new Map(
          checker
            .getPropertiesOfType(t)
            .filter((s) => /^[A-Z]/.test(s.name))
            .map((s) => [s.name, typeOf(s)]),
        );
      const [a, b] = [own(before), own(now)];
      for (const [part, t] of a) {
        if (!b.has(part)) say("breaking", name, "component", `${where}.${part} removed`, "there", "gone");
        else compareValue(name, `${where}.${part}`, t, b.get(part), depth + 1);
      }
      for (const part of b.keys()) if (!a.has(part)) say("info", name, "component", `${where}.${part}`, "", "new");
      return;
    }
    const [s, t] = [before.getCallSignatures(), now.getCallSignatures()];
    if (s.length) {
      if (!t.length) return say("breaking", name, "function", `${where} is no function any more`, short(text(before)), short(text(now)));
      if (same(before, now) || fits(now, before)) return;
      return say(
        "look",
        name,
        where.split(".").at(-1).startsWith("use") ? "hook" : "function",
        `${where}: called or answered differently`,
        short(text(before)),
        short(text(now)),
      );
    }
    compareGiven(name, kind, where, before, now, depth);
  }
  const modules = (dir) => {
    const found = new Map();
    for (const [path, e] of entries(dir)) {
      const file = e.types && program.getSourceFile(e.types);
      const symbol = file && checker.getSymbolAtLocation(file);
      if (symbol) found.set(path, new Map(checker.getExportsOfModule(symbol).map((x) => [x.name, resolved(x)])));
    }
    return found;
  };
  let compared = 0;
  for (const [name, { old, now }] of Object.entries(sides)) {
    const [a, b] = [modules(old), modules(now)];
    const seen = new Set();
    for (const [path, names] of a) {
      const others = b.get(path);
      if (!others) continue;
      for (const [x, before] of names) {
        const after = others.get(x);
        const from = `${name}${path.slice(1)}`;
        if (!after) {
          const elsewhere = [...b].find(([, n]) => n.has(x))?.[0];
          say(
            "breaking",
            name,
            "export",
            `${x} from ${from}`,
            before.flags & ts.SymbolFlags.Value ? "value" : "type",
            elsewhere ? `gone here, still in ${name}${elsewhere.slice(1)}` : "gone",
          );
          continue;
        }
        if (deprecated(after) && !deprecated(before)) say("info", name, "deprecated", x, "", noteOf(deprecated(after)));
        // The same declaration is exported from the package's root and from its own path.
        const key = `${x}|${before.declarations?.[0]?.pos}|${before.declarations?.[0]?.getSourceFile().fileName}`;
        if (seen.has(key)) continue;
        seen.add(key);
        compared++;
        if (before.flags & ts.SymbolFlags.Value) {
          if (!(after.flags & ts.SymbolFlags.Value)) say("breaking", name, "export", x, "value", "only a type");
          else compareValue(name, x, typeOf(before), typeOf(after), 0, /^KAESO_/.test(x) ? "variants" : "value");
        }
        if (before.flags & ts.SymbolFlags.Type) {
          if (!(after.flags & ts.SymbolFlags.Type)) {
            say("breaking", name, "export", x, "type", "no type any more");
            continue;
          }
          const [s, t] = [checker.getDeclaredTypeOfSymbol(before), checker.getDeclaredTypeOfSymbol(after)];
          if (same(s, t) && fits(s, t) && fits(t, s)) continue;
          const object = parts(s).some((m) => m.flags & ts.TypeFlags.Object) && !s.getCallSignatures().length;
          if (object) comparePassedIn(name, "type", x, s, t);
          else if (!same(s, t))
            say(
              fits(s, t) ? "info" : "breaking",
              name,
              "type",
              `${x} ${fits(s, t) ? "takes more (an app that lists every case has a new one)" : "takes less or something else"}`,
              short(text(s)),
              short(text(t)),
            );
        }
      }
      for (const x of others.keys()) if (!names.has(x)) say("info", name, "export", `${x} from ${name}${path.slice(1)}`, "", "new");
    }
  }

  // ---- values as they run: names of variants, tokens, icons
  const place = (name, at) => (at && !at.startsWith("[") ? `${name}.${at}` : `${name}${at}`);
  /** An icon: its shapes, each a tag with attributes. Its name is what an app uses, so new lines are a look, not something gone. */
  const isDrawing = (v) => Array.isArray(v) && v.length > 0 && v.every((x) => Array.isArray(x) && typeof x[0] === "string" && x[1]?.constructor === Object);
  const flat = (v, path = "", out = new Map(), depth = 0) => {
    if (isDrawing(v)) return out.set(path, JSON.stringify(v));
    // A list of plain values: which ones it has matters, not where each stands.
    if (Array.isArray(v) && v.every((x) => typeof x !== "object")) {
      for (const x of v) out.set(`${path}[${JSON.stringify(x)}]`, "there");
      return out;
    }
    if (v && typeof v === "object" && depth < 6 && !v.$$typeof) for (const [k, x] of Object.entries(v)) flat(x, path ? `${path}.${k}` : k, out, depth + 1);
    else if (typeof v !== "function") out.set(path, typeof v === "object" ? "{}" : JSON.stringify(v));
    return out;
  };
  for (const [name, { old, now }] of Object.entries(sides)) {
    const [a, b] = [entries(old), entries(now)];
    for (const [path, e] of a) {
      if (!e.file.endsWith(".js") || !b.has(path)) continue;
      let x, y;
      try {
        [x, y] = await Promise.all([import(pathToFileURL(e.file).href), import(pathToFileURL(b.get(path).file).href)]);
      } catch (error) {
        say("look", name, "value", `${name}${path.slice(1)} can't be loaded in Node`, "", error.message.split("\n")[0]);
        continue;
      }
      for (const k of Object.keys(x)) {
        if (!(k in y)) say("breaking", name, "export", `${k} from ${name}${path.slice(1)}, as it runs`, "there", "gone");
        else if (path === "." || path === "./theme" || path === "./format") {
          if (typeof x[k] === "function" || x[k]?.$$typeof) continue;
          const [p, q] = [flat(x[k]), flat(y[k])];
          for (const [at, v] of p) {
            const w = place(k, at);
            if (!q.has(at)) say("breaking", name, "constant", `${w} removed`, short(v ?? ""), "gone");
            else if (q.get(at) !== v)
              say(/^KAESO_/.test(k) && /class/i.test(at) ? "info" : "look", name, "constant", `${w} has another value`, short(v ?? ""), short(q.get(at) ?? ""));
          }
          for (const at of q.keys()) if (!p.has(at)) say("info", name, "constant", place(k, at), "", "new");
        }
      }
    }
  }

  // ---- the component registry: what is documented, with its defaults and meaning
  const registry = (dir) => {
    const found = new Map();
    const visit = (node, trail) => {
      if (Array.isArray(node)) return node.forEach((n) => visit(n, trail));
      if (!node || typeof node !== "object") return;
      const here = typeof node.name === "string" && (Array.isArray(node.props) || "description" in node) ? [...trail, node.name] : trail;
      if (Array.isArray(node.props)) {
        found.set(here.at(-1), { description: node.description });
        for (const p of node.props) if (p && typeof p === "object" && p.name) found.set(`${here.at(-1)}.${p.name}`, p);
      }
      for (const [k, v] of Object.entries(node)) if (k !== "props") visit(v, here);
    };
    visit(JSON.parse(read(join(dir, REGISTRY))).components, []);
    return found;
  };
  for (const [name, { old, now }] of Object.entries(sides)) {
    if (!existsSync(join(old, REGISTRY)) || !existsSync(join(now, REGISTRY))) continue;
    const [before, after] = [registry(old), registry(now)];
    for (const [what, p] of before) {
      const q = after.get(what);
      if (!q) say("look", name, "documented", `${what} is in the documentation no more`, p.type ?? "component", "gone");
      else {
        if ((p.default ?? null) !== (q.default ?? null)) say("look", name, "default", `${what}: another default`, p.default ?? "none", q.default ?? "none");
        if ((p.description ?? "") !== (q.description ?? ""))
          say("look", name, "meaning", `${what}: described differently`, short(p.description ?? ""), short(q.description ?? ""));
      }
    }
  }

  // ---- CSS
  const sheets = (dir, seen = new Set()) => {
    if (seen.has(dir) || !existsSync(join(dir, "dist"))) return "";
    seen.add(dir);
    const own = readdirSync(join(dir, "dist"))
      .filter((f) => f.endsWith(".css"))
      .map((f) => read(join(dir, "dist", f)))
      .join("\n");
    // What a stylesheet imports from a package that isn't compared here, such as Taso, an app gets with it.
    const others = new Set([...own.matchAll(/@import\s+"((?:@[\w-]+\/)?[\w-]+)\//g)].map((m) => m[1]).filter((n) => !(n in sides)));
    const at = (n) => [join(dir, "node_modules", n), join(dir, "../..", n)].find(existsSync);
    return [own, ...[...others].map(at).flatMap((d) => (d ? [sheets(realpathSync(d), seen)] : []))].join("\n");
  };
  const css = (dir) => sheets(dir).replace(/\/\*[\s\S]*?\*\//g, "");
  const names = (source, re) => new Set([...source.matchAll(re)].map((m) => m[1].replace(/\\(.)/g, "$1")));
  const walk = (dir) =>
    existsSync(dir)
      ? readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
          e.name === "node_modules" ? [] : e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)],
        )
      : [];
  /** What the published package's own guides write as code: in prose `ring` and `table` are words, not names. */
  const guides = (dir) =>
    [...walk(join(dir, "foundations")), ...["README.md", "AGENTS.md", REGISTRY].map((f) => join(dir, f))]
      .filter(existsSync)
      .map((f) => ({ file: relative(dir, f), text: (read(f).match(/`[^`]+`/g) ?? []).join("\n") }));
  const toldIn = (all, name) => {
    const re = new RegExp(`(?<![\\w-])${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?![\\w-])`);
    return all.filter((g) => re.test(g.text)).map((g) => g.file);
  };
  const KINDS = {
    "custom property": /(?<![\w-])(--[a-z][\w-]*)\s*:/gi,
    utility: /@utility\s+([\w*-]+)/g,
    class: /\.((?:\\.|[a-z_-])(?:\\.|[\w-])*)/gi,
    keyframes: /@keyframes\s+([\w-]+)/g,
    "data attribute": /\[(data-[\w-]+)/g,
  };
  for (const [name, { old, now }] of Object.entries(sides)) {
    const [a, b] = [css(old), css(now)];
    const told = guides(old);
    for (const [kind, re] of Object.entries(KINDS)) {
      const [x, y] = [names(a, re), names(b, re)];
      for (const n of x) {
        if (y.has(n) || (kind === "class" && /^\d/.test(n))) continue;
        // The classes Tailwind writes are those the library itself uses, as its README says; an app brings its own.
        const by = kind === "class" ? [] : toldIn(told, n.replace(/-?\*$/, ""));
        // A tokens package is its custom properties; a component library's own sheet holds only those it uses itself.
        const promised = by.length || (kind === "custom property" && name.endsWith("tokens"));
        say(promised ? "breaking" : "look", name, kind, `${n} gone from the stylesheet`, by.length ? `named in ${by.join(", ")}` : "named in no guide", "gone");
      }
      if (kind !== "class") for (const n of y) if (!x.has(n)) say("info", name, kind, n, "", "new");
    }
  }
  /** Each custom property's value for each selector of the tokens' own sheets. */
  const values = (source) => {
    const found = new Map();
    const stack = [];
    for (const m of source.matchAll(/([^{};]*)([{};])/g)) {
      const [, body, end] = m;
      if (end === "{") stack.push(body.trim().replace(/\s+/g, " "));
      else {
        const d = /^\s*(--[\w-]+)\s*:\s*([\s\S]+)$/.exec(body);
        if (d) found.set(`${stack.join(" ")} ${d[1]}`, d[2].trim().replace(/\s+/g, " "));
        if (end === "}") stack.pop();
      }
    }
    return found;
  };
  for (const [name, { old, now }] of Object.entries(sides)) {
    if (!name.endsWith("tokens")) continue;
    const [a, b] = [values(css(old)), values(css(now))];
    for (const [k, v] of a) if (b.has(k) && b.get(k) !== v) say("look", name, "token value", k, v, b.get(k));
  }

  // ---- files an app can reach through `exports` by a path of its own, and the rest
  for (const [name, { old, now }] of Object.entries(sides)) {
    const after = new Set(walk(join(now, "dist")).map((f) => relative(now, f)));
    const gone = walk(join(old, "dist"))
      .map((f) => relative(old, f))
      .filter((f) => !after.has(f) && !/\/chunks\/|\.map$|dist\/types\//.test(f));
    const reachable = new Set([...entries(old).values()].map((e) => relative(old, e.file)));
    for (const f of gone)
      say(reachable.has(f) ? "breaking" : "info", name, "file", f, reachable.has(f) ? "reachable" : "not reachable through exports", "gone");
  }

  return { compared, findings };
}

/** The published packages in a folder of their own, with the checkout's dependencies, so only our declarations can differ. */
function published(root, packages, version) {
  const temp = mkdtempSync(join(tmpdir(), "public-api-"));
  process.on("exit", () => rmSync(temp, { recursive: true, force: true }));
  const modules = join(temp, "node_modules");
  const sides = {};
  for (const [name, folder] of Object.entries(packages)) {
    const old = join(modules, name);
    mkdirSync(old, { recursive: true });
    const file = execFileSync("npm", ["pack", "--silent", "--fetch-retries=5", `${name}@${version}`], { cwd: temp, encoding: "utf8" })
      .trim()
      .split("\n")
      .at(-1);
    execFileSync("tar", ["-xzf", join(temp, file), "-C", old, "--strip-components=1"]);
    sides[name] = { old, now: join(root, folder) };
  }
  const installed = Object.values(packages).map((folder) => join(root, folder, "node_modules"));
  // What a package of ours uses by way of Taso now, it used itself before.
  const taso = installed.map((from) => join(from, "@logicplanes/taso")).filter(existsSync);
  for (const from of [...installed, ...taso.map((at) => join(realpathSync(at), "../.."))]) {
    const names = readdirSync(from).flatMap((n) => (n.startsWith(".") ? [] : n.startsWith("@") ? readdirSync(join(from, n)).map((s) => `${n}/${s}`) : [n]));
    for (const n of names) {
      if (n in packages || existsSync(join(modules, n))) continue;
      mkdirSync(dirname(join(modules, n)), { recursive: true });
      symlinkSync(realpathSync(join(from, n)), join(modules, n));
    }
  }
  return sides;
}

/** Which breaking findings nobody has accepted, and which accepted ones no longer apply. */
export function judge(findings, accepted) {
  const matches = (f, a) => f.package === a.package && f.what === a.what;
  const breaking = findings.filter((f) => f.level === "breaking");
  return {
    open: breaking.filter((f) => !accepted.some((a) => matches(f, a))),
    stale: accepted.filter((a) => !breaking.some((f) => matches(f, a))),
  };
}

async function main() {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const packages = { "@logicplanes/kaeso-ui": "packages/ui", "@logicplanes/kaeso-tokens": "packages/tokens" };
  const args = process.argv.slice(2);
  const all = args.includes("--all");
  const version = args.find((a) => !a.startsWith("--")) ?? "latest";
  const accepted = JSON.parse(read(join(root, "scripts/public-api-accepted.json")));
  const ts = createRequire(join(root, "packages/ui/package.json"))("typescript");
  const sides = published(root, packages, version);
  const against = pkgOf(Object.values(sides)[0].old).version;
  const { compared, findings } = await compare(sides, ts);
  const line = (f) => `${f.package}: ${f.what}${f.before || f.now ? ` (${f.before || "nothing"} → ${f.now || "nothing"})` : ""}`;
  if (all) for (const f of findings.filter((x) => x.level !== "breaking")) console.log(`${f.level}  ${f.kind}  ${line(f)}`);
  const { open, stale } = judge(findings, accepted);
  for (const f of open) console.log(`${process.env.GITHUB_ACTIONS ? "::error::" : "breaking  "}${line(f)}`);
  for (const a of stale)
    console.log(
      `${process.env.GITHUB_ACTIONS ? "::notice::" : "note  "}${a.package}: "${a.what}" is accepted in public-api-accepted.json but doesn't apply to ${against}; it can go.`,
    );
  console.log(`${compared} exports compared with ${against}: ${open.length} breaking${accepted.length ? `, ${accepted.length - stale.length} accepted` : ""}.`);
  if (!open.length) return;
  console.log(
    "A patch release may not take any of this from an app. Keep it, deprecated until the next minor release. What that release may take goes into scripts/public-api-accepted.json as { package, what, reason }.",
  );
  process.exitCode = 1;
}

if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) await main();
