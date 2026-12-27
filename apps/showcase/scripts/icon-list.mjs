import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import ts from "typescript";

const plain = (node) => (ts.isAsExpression(node) || ts.isSatisfiesExpression(node) ? plain(node.expression) : node);
const nameOf = (property) => property.name.getText().replace(/^["']|["']$/g, "");

function value(node) {
  const n = plain(node);
  if (ts.isObjectLiteralExpression(n)) return Object.fromEntries(n.properties.map((p) => [nameOf(p), value(p.initializer)]));
  if (ts.isArrayLiteralExpression(n)) return n.elements.map(value);
  return n.text;
}

function constant(code, name) {
  const file = ts.createSourceFile("icons.ts", code, ts.ScriptTarget.Latest, true);
  for (const statement of file.statements) {
    if (!ts.isVariableStatement(statement)) continue;
    for (const d of statement.declarationList.declarations) if (d.name.getText() === name) return d.initializer;
  }
  throw new Error(`no ${name} in the icons' files`);
}

/** Every name of the vocabulary that is meant to be used: one marked as deprecated is no icon to choose. */
export function vocabulary(code) {
  return plain(constant(code, "icons"))
    .properties.filter((p) => !ts.getJSDocDeprecatedTag(p))
    .map(nameOf);
}

/** The icons as the page shows them, in the order of their meanings, and the names nobody has explained. */
export function iconEntries(names, meanings, words) {
  const icons = [];
  for (const [group, means] of Object.entries(meanings))
    for (const [name, says] of Object.entries(means))
      if (names.includes(name)) icons.push({ group, name, says, where: words[name]?.where ?? "", also: words[name]?.also ?? [] });
  return { icons, missing: names.filter((name) => !icons.some((icon) => icon.name === name)) };
}

export function readIcons(root) {
  const read = (path) => readFileSync(join(root, path), "utf8");
  const library = "../../packages/ui/src/icons/";
  const own = existsSync(join(root, library, "meanings.ts"));
  const names = vocabulary(read(`${library}vocabulary.ts`));
  const from = own ? `${library}meanings.ts` : "src/lib/icon-meanings.ts";
  const meanings = value(constant(read(from), "iconMeanings"));
  const words = value(constant(read("src/lib/icon-words.ts"), "iconWords"));
  // Until the library marks them itself: two names for a drawing that another name already has.
  const twice = own ? [] : ["switcher", "reveal"];
  const entries = iconEntries(
    names.filter((name) => !twice.includes(name)),
    meanings,
    words,
  );
  // Where the meanings were read, as the repository names it.
  return { ...entries, from: join("apps/showcase", from) };
}
