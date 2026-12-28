import { readFileSync } from "node:fs";
import { join } from "node:path";
import { slug } from "./localized-heading-ids.mjs";

const HOLE = /⟦(\d+)⟧/g;
const oneLine = (text) => text.replace(/\s+/g, " ").trim();
const prose = (text) =>
  text
    .replace(/<[A-Za-z/][^>]*>/g, " ")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/^[|\s-]+$/gm, " ")
    .replace(/[`*|#]/g, "");

/**
 * The headings of a guide with the text under each, its code included, as the search reads them. `read` gives the file a guide
 * takes its code from (`import code from "~/…?raw"`).
 */
export function sectionsOf(markdown, lang, read = () => "") {
  const files = new Map([...markdown.matchAll(/^import (\w+) from "~\/([^"]+)\?raw";$/gm)].map(([, name, path]) => [name, path]));
  const codes = [];
  // Code keeps its own signs, and a line in it that starts like a heading is none.
  const hole = (code) => ` ⟦${codes.push(code) - 1}⟧ `;
  const body = markdown
    .replace(/^---\n[\s\S]*?\n---\n/, "")
    .replace(/```\w*\n([\s\S]*?)```/g, (_, code) => hole(code))
    .replace(/<CodeView[^>]*?code=\{`([\s\S]*?)`\}[^>]*\/>/g, (_, code) => hole(code.replaceAll("\\n", "\n")))
    .replace(/<CodeView[^>]*?code=\{(\w+)\}[^>]*\/>/g, (_, name) => hole(files.has(name) ? read(files.get(name)) : ""));
  const seen = new Map();
  return body
    .split(/^(?=#{2,3} )/m)
    .slice(1)
    .map((part) => {
      const [first, ...rest] = part.split("\n");
      const title = oneLine(prose(first));
      const base = `${lang === "en" ? "" : `${lang.toLowerCase()}-`}${slug(title)}`;
      const count = seen.get(base) ?? 0;
      seen.set(base, count + 1);
      return { id: count ? `${base}-${count}` : base, title, text: oneLine(prose(rest.join("\n")).replace(HOLE, (_, n) => codes[n])) };
    });
}

const GUIDES = {
  "/installation": (lang) => `src/guides/installation/${lang}.mdx`,
  "/theming": (lang) => `src/guides/theming/${lang}.mdx`,
  "/moving-up": (lang) => `src/guides/moving-up/${lang}.mdx`,
  "/for-agents": (lang) => (lang === "en" ? "../../packages/ui/AGENTS.md" : `src/guides/for-agents/${lang}.md`),
};

export function guideSections(root, lang) {
  const read = (path) => readFileSync(join(root, path), "utf8");
  return Object.entries(GUIDES).flatMap(([path, file]) => sectionsOf(read(file(lang)), lang, (code) => read(`src/${code}`)).map((s) => ({ path, ...s })));
}
