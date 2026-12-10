import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { Rollup } from "vite";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { LOCALES } from "../../src/i18n/locales.ts";
import { inlineContent } from "../../../../scripts/csp.mjs";
import { liveDate, readReleases, type Lastmod } from "../../../../scripts/lastmod.mjs";
import { buildDocs, changelogOf, kaesoVersion } from "./docs.ts";
import { htmlFiles, kaesoDocs } from "./plugin.ts";
import { moveStyles, notFoundPath, prerenderSite, prerenderTargets, styleSheet, withBody, type RenderPage } from "./prerender.ts";

const docsRoot = fileURLToPath(new URL("../..", import.meta.url));
const FIXTURES = "e2e/fixtures/content";
const SITE = "https://docs.kaeso.app";
const docs = buildDocs(join(docsRoot, FIXTURES), docsRoot, kaesoVersion(docsRoot));
// The page code is the app's, compiled by Vitest as it is by the build; this project type-checks only the scripts.
const serverEntry = join(docsRoot, "src/entry-server.tsx");
const { renderPage } = (await import(/* @vite-ignore */ serverEntry)) as { renderPage: RenderPage };

const textOf = (html: string) =>
  html
    .replace(/<(script|style)\b[\s\S]*?<\/\1>/g, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/&[#\w]+;/g, " ")
    .replace(/\s+/g, " ")
    .trim();

// A Chinese character counts as a word, as search engines count them.
const wordsOf = (text: string) =>
  (text.match(/[\u4e00-\u9fff]/g)?.length ?? 0) +
  text
    .replace(/[\u4e00-\u9fff]/g, " ")
    .split(/\s+/)
    .filter(Boolean).length;

const canonicalOf = (html: string) => [...html.matchAll(/<link rel="canonical" href="([^"]*)"/g)].map((m) => m[1]);
const noindex = (html: string) => html.includes('<meta name="robots" content="noindex" />');

const bodyOf = (html: string) => /<div id="root"[^>]*>([\s\S]*)<\/div>\s*<\/body>/.exec(html)?.[1] ?? "";

describe("rendering the pages into their HTML", () => {
  let outDir = "";

  beforeAll(async () => {
    outDir = mkdtempSync(join(tmpdir(), "kaeso-docs-prerender-"));
    const template = readFileSync(join(docsRoot, "index.html"), "utf8").replace(/<script type="module"[^>]*><\/script>/, "");
    writeFileSync(join(outDir, "index.html"), template);
    const chunk = (fileName: string, facadeModuleId: string | null, isEntry = false) =>
      ({ type: "chunk", fileName, facadeModuleId, imports: [], isEntry }) as unknown as Rollup.OutputChunk;
    const bundle = Object.fromEntries(
      [
        chunk("assets/index.js", "/src/main.tsx", true),
        ...LOCALES.map((l) => chunk(`assets/site-${l}.js`, `\0kaeso-docs:site/${l}`)),
        chunk("assets/ui-de.js", "/repo/packages/ui/dist/chunks/de-abc.js"),
        chunk("assets/ui-zh.js", "/repo/packages/ui/dist/chunks/zh-CN-abc.js"),
      ].map((c) => [c.fileName, c]),
    );
    const plugin = kaesoDocs({ root: docsRoot, contentDir: FIXTURES, editBase: "https://example.com/edit/", siteUrl: SITE, version: "1.0.0" }) as unknown as {
      config: (c: object, env: { command: string }) => void;
      writeBundle: (output: { dir: string }, bundle: Rollup.OutputBundle) => void;
    };
    plugin.config({}, { command: "build" });
    plugin.writeBundle({ dir: outDir }, bundle);
    await prerenderSite(outDir, prerenderTargets(docs, htmlFiles), renderPage);
  }, 60_000);

  afterAll(() => rmSync(outDir, { recursive: true, force: true }));

  const sitemap = () => [...readFileSync(join(outDir, "sitemap.xml"), "utf8").matchAll(/<loc>([^<]*)<\/loc>/g)].map((m) => ({ loc: m[1] ?? "" }));
  const fileOf = (loc: string) => {
    const path = loc.slice(SITE.length) || "/";
    return join(outDir, htmlFiles(path, false)[0] ?? "");
  };

  it("writes every page in the sitemap with its text, one heading and itself as the canonical address", () => {
    const urls = sitemap();
    expect(urls.length).toBe(docs.sites.en.metas.length * LOCALES.length);
    for (const { loc } of urls) {
      const html = readFileSync(fileOf(loc), "utf8");
      const body = bodyOf(html);
      expect(canonicalOf(html), loc).toEqual([loc]);
      expect(body.match(/<h1\b/g), loc).toHaveLength(1);
      expect(wordsOf(textOf(body)), loc).toBeGreaterThan(40);
      expect(html, loc).toContain(`data-path="${loc.slice(SITE.length) || "/"}"`);
    }
  });

  it("dates every page in the sitemap and in its article by the fixture pages' lastmod.json and the releases", () => {
    const manifest = JSON.parse(readFileSync(join(docsRoot, "e2e/fixtures/lastmod.json"), "utf8")) as Lastmod;
    const releases = readReleases(changelogOf(docsRoot));
    const live = (page: string) => liveDate(manifest[page] ?? { hash: "", date: "", since: "0.0.0" }, releases);
    const xml = readFileSync(join(outDir, "sitemap.xml"), "utf8");
    expect(xml.match(/<lastmod>/g)).toHaveLength(sitemap().length);
    expect(xml).toContain(`<loc>${SITE}/de/guides/keys-and-limits</loc>\n    <lastmod>${live("/de/guides/keys-and-limits")}</lastmod>`);
    const keys = readFileSync(join(outDir, "zh-CN/guides/keys-and-limits.html"), "utf8");
    expect(keys).toContain(`"dateModified":"${live("/zh-CN/guides/keys-and-limits")}"`);
  });

  it("writes the page's own words in its language, and links to other pages as plain links", () => {
    const keys = readFileSync(join(outDir, "guides/keys-and-limits.html"), "utf8");
    expect(textOf(bodyOf(keys))).toContain("Keys and limits Create a key for an app and keep its spending inside a budget.");
    expect(bodyOf(keys)).toMatch(/<a [^>]*href="\/guides\/provider-keys"/);
    expect(bodyOf(keys)).toContain('aria-current="page"');
    const german = readFileSync(join(outDir, "de/guides/keys-and-limits.html"), "utf8");
    expect(german).toContain('<html lang="de">');
    expect(bodyOf(german)).toMatch(/<a [^>]*href="\/de\/guides\/provider-keys"/);
    const chinese = readFileSync(join(outDir, "zh-CN/guides/keys-and-limits.html"), "utf8");
    expect(chinese).toContain('<html lang="zh-CN">');
    expect(textOf(bodyOf(chinese))).toMatch(/[一-鿿]{4}/);
  });

  it("draws every code group on its first tab, with no inline script or style attribute", () => {
    const keys = bodyOf(readFileSync(join(outDir, "guides/keys-and-limits.html"), "utf8"));
    expect(keys).toMatch(/<button[^>]*role="tab"[^>]*aria-selected="true"[^>]*>curl</);
    expect(keys).toMatch(/<button[^>]*role="tab"[^>]*aria-selected="false"[^>]*>Python</);
    for (const { loc } of sitemap()) {
      const found = inlineContent(bodyOf(readFileSync(fileOf(loc), "utf8")));
      expect([found.styleAttributes, found.scripts, found.handlers], loc).toEqual([[], [], []]);
    }
  });

  it("writes each language's not-found page into its 404.html, which no sitemap lists", () => {
    for (const [file, heading] of [
      ["404.html", "Not found"],
      ["de/404.html", "Nicht gefunden"],
      ["zh-CN/404.html", "未找到"],
    ] as const) {
      const html = readFileSync(join(outDir, file), "utf8");
      expect(noindex(html)).toBe(true);
      expect(bodyOf(html).match(/<h1\b/g)).toHaveLength(1);
      expect(textOf(bodyOf(html))).toContain(heading);
    }
    expect(sitemap().some((u) => u.loc.endsWith("/404"))).toBe(false);
  });
});

describe("the parts of the prerender step", () => {
  let dir = "";
  afterAll(() => dir && rmSync(dir, { recursive: true, force: true }));

  it("moves style attributes into an attribute a stylesheet matches, keeping their text", () => {
    const { body, styles } = moveStyles(
      '<div style="width:248px"><p title="a style=&quot;b&quot;">style="text"</p><i style="font-family:&quot;Inter&quot;"></i></div>',
    );
    expect(body).toBe(
      '<div data-prerender-style="width:248px"><p title="a style=&quot;b&quot;">style="text"</p><i data-prerender-style="font-family:&quot;Inter&quot;"></i></div>',
    );
    expect([...styles]).toEqual(["width:248px", 'font-family:"Inter"']);
  });

  it("writes each style as rules that win over the library's classes, as an inline style does", () => {
    expect(styleSheet(["width:248px", "--k-sidebar-width:248px;transform:translate(0px, 0px)"])).toBe(
      [
        '[data-prerender-style="--k-sidebar-width:248px;transform:translate(0px, 0px)"]{--k-sidebar-width:248px !important;transform:translate(0px, 0px) !important}',
        '[data-prerender-style="width:248px"]{width:248px !important}',
      ].join("\n"),
    );
    expect(() => styleSheet(['font-family:"Inter"'])).toThrow('can\'t move the style "font-family:"Inter"" into a stylesheet');
    expect(() => styleSheet(["background:url(x.png)"])).toThrow("can't move the style");
  });

  it("renders into the one empty mount point and links the stylesheet", () => {
    const html = '<html><head>\n  </head><body><div id="root"></div></body></html>';
    expect(withBody(html, '/a"b', "<main></main>", "assets/prerender-x.css")).toBe(
      '<html><head>\n    <link rel="stylesheet" href="/assets/prerender-x.css" />\n  </head><body><div id="root" data-path="/a&quot;b"><main></main></div></body></html>',
    );
    expect(() => withBody("<html><head></head><body></body></html>", "/a", "", "x.css")).toThrow("the page for /a has no single empty");
    expect(() => withBody('<div id="root"></div>', "/a", "", "x.css")).toThrow("the page for /a has no </head>");
  });

  it("refuses a page that renders as not found, and a not-found page that renders as a page", async () => {
    dir = mkdtempSync(join(tmpdir(), "kaeso-docs-prerender-"));
    const file = join(dir, "a.html");
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, '<head></head><div id="root"></div>');
    const target = { path: "/a", files: ["a.html"], found: true };
    await expect(prerenderSite(dir, [target], async () => ({ html: "", found: false }))).rejects.toThrow("/a rendered the not-found page");
    await expect(prerenderSite(dir, [{ ...target, found: false }], async () => ({ html: "", found: true }))).rejects.toThrow("/a rendered a page");
    expect(notFoundPath("en")).toBe("/404");
    expect(notFoundPath("zh-CN")).toBe("/zh-CN/404");
  });

  it("renders the not-found page for an address no page has", async () => {
    expect((await renderPage("/de/nowhere")).found).toBe(false);
    expect((await renderPage("/de/guides/keys-and-limits")).found).toBe(true);
  });
});
