import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { LOCALES, localePrefix, type Locale } from "../../src/i18n/locales.ts";
import { STYLE_ATTRIBUTE } from "../../src/page/prerender-style.ts";
import type { Docs } from "./docs.ts";

export interface RenderedPage {
  html: string;
  found: boolean;
}

export type RenderPage = (path: string) => Promise<RenderedPage>;

export interface PrerenderTarget {
  path: string;
  files: string[];
  found: boolean;
}

const MOUNT = '<div id="root"></div>';

const escapeAttribute = (s: string) => s.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");

// No page has this address in any language, so it renders the language's not-found page.
export const notFoundPath = (locale: Locale) => `${localePrefix(locale)}/404`;

const ENTITIES: Readonly<Record<string, string>> = { amp: "&", lt: "<", gt: ">", quot: '"', "#x27": "'", "#39": "'" };
const decode = (s: string) => s.replace(/&(amp|lt|gt|quot|#x27|#39);/g, (_, name: string) => ENTITIES[name] ?? "");

// The policy allows no style attribute, and the library sets some (a sidebar's width, a visually hidden input). The
// build moves each into an attribute a stylesheet matches, so the page looks the same before its script runs; the
// script puts them back as inline styles before React takes the page over. Text and other attributes can't hold
// ` style="`: React writes a quote in them as &quot;.
export function moveStyles(body: string): { body: string; styles: Set<string> } {
  const styles = new Set<string>();
  const moved = body.replace(/ style="([^"]*)"/g, (_, value: string) => {
    styles.add(decode(value));
    return ` ${STYLE_ATTRIBUTE}="${value}"`;
  });
  return { body: moved, styles };
}

export function styleSheet(styles: Iterable<string>): string {
  return [...styles]
    .sort()
    .map((style) => {
      if (/["\\<]|url\(/i.test(style)) throw new Error(`prerender: can't move the style "${style}" into a stylesheet`);
      const declarations = style
        .split(";")
        .map((d) => d.trim())
        .filter(Boolean)
        .map((d) => `${d} !important`);
      return `[${STYLE_ATTRIBUTE}="${style}"]{${declarations.join(";")}}`;
    })
    .join("\n");
}

export function withBody(html: string, path: string, body: string, stylesheet: string): string {
  if (html.split(MOUNT).length !== 2) throw new Error(`prerender: the page for ${path} has no single empty ${MOUNT} to render into`);
  if (!html.includes("</head>")) throw new Error(`prerender: the page for ${path} has no </head>`);
  return html
    .replace("</head>", () => `  <link rel="stylesheet" href="/${stylesheet}" />\n  </head>`)
    .replace(MOUNT, () => `<div id="root" data-path="${escapeAttribute(path)}">${body}</div>`);
}

export function prerenderTargets(docs: Docs, htmlFiles: (path: string, isFolderIndex: boolean) => string[]): PrerenderTarget[] {
  return LOCALES.flatMap((locale) => {
    const site = docs.sites[locale];
    const pages = site.metas.map((meta) => {
      const page = site.pages.find((p) => p.path === meta.path);
      return { path: meta.path, files: htmlFiles(meta.path, page?.local.endsWith("index.md") ?? false), found: true };
    });
    const folder = locale === LOCALES[0] ? "" : `${locale}/`;
    return [...pages, { path: notFoundPath(locale), files: [`${folder}404.html`], found: false }];
  });
}

export async function prerenderSite(outDir: string, targets: PrerenderTarget[], render: RenderPage): Promise<{ pages: number; stylesheet: string }> {
  const rendered: { target: PrerenderTarget; body: string }[] = [];
  const styles = new Set<string>();
  for (const target of targets) {
    const page = await render(target.path);
    if (page.found !== target.found) throw new Error(`prerender: ${target.path} rendered ${page.found ? "a page" : "the not-found page"}`);
    const moved = moveStyles(page.html);
    for (const style of moved.styles) styles.add(style);
    rendered.push({ target, body: moved.body });
  }
  const css = `${styleSheet(styles)}\n`;
  const stylesheet = `assets/prerender-${createHash("sha256").update(css).digest("base64url").slice(0, 8)}.css`;
  mkdirSync(dirname(join(outDir, stylesheet)), { recursive: true });
  writeFileSync(join(outDir, stylesheet), css);
  for (const { target, body } of rendered)
    for (const file of target.files) {
      const at = join(outDir, file);
      writeFileSync(at, withBody(readFileSync(at, "utf8"), target.path, body, stylesheet));
    }
  return { pages: targets.length, stylesheet };
}
