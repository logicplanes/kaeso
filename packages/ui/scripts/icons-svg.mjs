import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";

const USAGE = `Writes Kaeso's icons as SVG files, black on nothing, for places that can't use the React library, such as an Xcode asset catalog. It reads the built library, so run pnpm build:packages first.

  pnpm --filter @logicplanes/kaeso-ui icons:svg --out <dir> [--size xs|sm|md|lg|xl] [--filled] [name...]

Names are the vocabulary's (ai/icons.md); without one, every icon is written. --filled writes the filled form as <name>-filled.svg.`;

export function iconSvg(Icon, icon, { size = "sm", filled = false } = {}) {
  return renderToStaticMarkup(createElement(Icon, { icon, size, filled }))
    .replace("<svg ", '<svg xmlns="http://www.w3.org/2000/svg" ')
    .replace(/ (?:class|aria-hidden|focusable)="[^"]*"/g, "")
    .replaceAll("currentColor", "#000");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: { out: { type: "string" }, size: { type: "string" }, filled: { type: "boolean" }, help: { type: "boolean" } },
  });
  if (values.help || !values.out) {
    console.log(USAGE);
    process.exit(values.help ? 0 : 1);
  }
  const built = new URL("../dist/components/icon.js", import.meta.url);
  if (!existsSync(built)) {
    console.error("icons: the library isn't built yet; run `pnpm build:packages` first");
    process.exit(1);
  }
  const { Icon, icons } = await import(built.href);
  const names = positionals.length ? positionals : Object.keys(icons);
  const unknown = names.filter((name) => !Object.hasOwn(icons, name));
  if (unknown.length) {
    console.error(`icons: ${unknown.join(", ")} not in the vocabulary; ai/icons.md lists every name`);
    process.exit(1);
  }
  const out = resolve(process.env.INIT_CWD ?? process.cwd(), values.out);
  mkdirSync(out, { recursive: true });
  for (const name of names) writeFileSync(join(out, `${name}${values.filled ? "-filled" : ""}.svg`), `${iconSvg(Icon, icons[name], values)}\n`);
  console.log(`icons: wrote ${names.length} to ${out}`);
}
