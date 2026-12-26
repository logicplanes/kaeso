// styles.css is for apps without Tailwind, so what only another utility could change is written out: a measure of the spacing
// scale is its number, and a part of a shadow, a figure or a content that no utility here sets is what it starts as.
const REGISTERED = /@property (--tw-[\w-]+)\{[^}]*\}|@layer properties\{(?:[^{}]*\{)+[^{}]*\}+/g;
export function writtenOut(sheet) {
  const starts = new Map(
    [...sheet.matchAll(REGISTERED)].flatMap(([rule]) => [...rule.matchAll(/(?<=[{;])(--tw-[\w-]+):([^;}]*)/g)].map(([, name, value]) => [name, value])),
  );
  const rules = sheet.replace(REGISTERED, "");
  for (const name of starts.keys()) if (rules.includes(`${name}:`)) starts.delete(name);
  return sheet
    .replace(/calc\(var\(--spacing-(\d+)\) ?\* ?-1\)|calc\(-1 ?\* ?var\(--spacing-(\d+)\)\)/g, (_, a, b) => ((a ?? b) === "0" ? "0px" : `-${a ?? b}px`))
    .replace(/var\(--spacing-(\d+)\)/g, "$1px")
    .replace(/var\((--tw-[\w-]+)(?:,\s*)?\)/g, (read, name) => (starts.has(name) ? starts.get(name).replace("initial", "") : read))
    .replace(/(?<=box-shadow:)(?:0 0 #0000,\s*)+/g, "")
    .replace(/--tw-shadow:([^;}]*);box-shadow:var\(--tw-shadow\)/g, "box-shadow:$1");
}
// Tailwind registers the parts of a shadow, a ring and a weight that no utility here ever reads: they stay out of what is sent.
export function withoutUnread(sheet) {
  const read = (name) => sheet.includes(`var(${name}`);
  return sheet
    .replace(/@property (--tw-[\w-]+)\{[^}]*\}/g, (rule, name) => (read(name) ? rule : ""))
    .replace(/(?<=[{;])(--tw-[\w-]+):[^;{}]*(?:;|(?=\}))/g, (declaration, name) => (read(name) ? declaration : ""));
}
