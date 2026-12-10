import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { datePages, pageText, sourcesOf } from "./lastmod.mjs";
import { sitemapXml } from "./sitemap.mjs";

const html = (main, aside = "<nav>Button Badge</nav>") =>
  `<!doctype html><html><head><title>Button</title></head><body>${aside}<main class="x"><h1>Button</h1>` +
  `<astro-island props='{"a":"<b>"}'><p>Starts an action.</p></astro-island>${main}<script>let a = "<p>";</script></main></body></html>`;

test("a page's text is what its main element says, its scripts, markup, escaping and the shared sidebar left out", () => {
  assert.equal(pageText(html("<pre>&lt;Button&gt;</pre>")), "ButtonStarts an action.<Button>");
  assert.equal(pageText(html('<pre><span class="a">&#x3C;</span><span>Button</span>&gt;</pre>')), pageText(html("<pre>&lt;Button></pre>")));
  assert.equal(pageText(html("", "<nav>Button Badge Card</nav>")), pageText(html("")));
  assert.equal(pageText(html('<p class="other">v1.4.0</p>'), "1.4.0"), pageText(html("<p>v1.5.2</p>"), "1.5.2"));
  assert.equal(pageText(html("<p>Uses 21.4.0 and 1.4.01</p>"), "1.4.0"), "ButtonStarts an action.Uses 21.4.0 and 1.4.01");
  assert.equal(pageText("<body>No main</body>"), "");
  assert.equal(pageText("<main><p>Text</p><scr<script>x</script>ipt>alert(1)</script><st<style>a</style>yle>b</style></main>"), "Text");
});

test("a page is dated from history by its page and guide, or a component's demo and source", () => {
  const root = fileURLToPath(new URL("..", import.meta.url));
  assert.deepEqual(sourcesOf("/de/components/button", root), ["src/demos/button.tsx", "../../packages/ui/src/components/button"]);
  assert.deepEqual(sourcesOf("/zh-CN/installation", root), ["src/pages/[...lang]/installation.astro", "src/guides/installation/zh-CN.mdx"]);
  assert.deepEqual(sourcesOf("/for-agents", root), ["src/pages/[...lang]/for-agents.astro", "../../packages/ui/AGENTS.md"]);
  assert.deepEqual(sourcesOf("/de/for-agents", root), ["src/pages/[...lang]/for-agents.astro", "src/guides/for-agents/de.md"]);
  assert.deepEqual(sourcesOf("/", root), ["src/pages/[...lang]/index.astro", "src/components/ComponentGrid.tsx"]);
  assert.deepEqual(sourcesOf("/components/nothing-here", root), []);
});

test("the build fails on a page whose text changed since its date, writing dates it today, and a release dates it its day", () => {
  const top = mkdtempSync(join(tmpdir(), "kaeso-showcase-"));
  const root = join(top, "apps/showcase");
  mkdirSync(root, { recursive: true });
  try {
    const pages = { "/": html("<p>Components</p>"), "/de/components/button": html("<p>Startet eine Aktion.</p>") };
    const options = { root, addresses: Object.keys(pages), htmlOf: (address) => pages[address], version: "1.4.0" };
    assert.deepEqual(datePages(options).problems, ["lastmod.json is missing; run `pnpm --filter kaeso-showcase lastmod`"]);
    datePages({ ...options, mode: "write", now: new Date("2026-11-21T09:00:00Z") });
    assert.deepEqual(datePages(options).problems, []);
    pages["/de/components/button"] = html("<p>Startet eine Aktion, sofort.</p>");
    assert.deepEqual(datePages(options).problems, [
      "/de/components/button changed since 2026-11-21, the date lastmod.json gives it",
      "run `pnpm --filter kaeso-showcase lastmod` to date them",
    ]);
    const { dates } = datePages({ ...options, mode: "write", now: new Date("2026-12-10T09:00:00Z") });
    assert.deepEqual(dates, { "/": "2026-11-21", "/de/components/button": "2026-12-10" });
    assert.match(readFileSync(join(root, "lastmod.json"), "utf8"), /^\{\n {2}"\/": \{ "hash": "[\w-]{22}", "date": "2026-11-21", "since": "1.4.0" \},\n/);
    writeFileSync(join(top, "CHANGELOG.md"), "## [Unreleased]\n\n## [1.5.0] - 2026-12-14\n\n## [1.4.0] - 2026-11-01\n");
    assert.deepEqual(datePages({ ...options, version: "1.5.0" }).dates, { "/": "2026-12-14", "/de/components/button": "2026-12-14" });
    writeFileSync(join(root, "lastmod.json"), "{}\n");
    const seeded = datePages({ ...options, mode: "seed", now: new Date("2026-12-10T09:00:00Z") });
    assert.equal(seeded.dates["/"], "2026-12-14");
  } finally {
    rmSync(top, { recursive: true, force: true });
  }
});

test("the sitemap gives each page its date", () => {
  const xml = sitemapXml("https://ui.kaeso.app", ["/components/button", "/de/components/button"], { "/components/button": "2026-11-21" });
  assert.match(xml, /<loc>https:\/\/ui\.kaeso\.app\/components\/button<\/loc>\n {4}<lastmod>2026-11-21<\/lastmod>/);
  assert.doesNotMatch(xml, /de\/components\/button<\/loc>\n {4}<lastmod>/);
});
