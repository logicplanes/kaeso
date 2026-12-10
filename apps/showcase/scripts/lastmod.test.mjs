import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { datePages, pageText, sourcesOf } from "./lastmod.mjs";
import { sitemapXml } from "./sitemap.mjs";

const html = (main, aside = "<nav>Button Badge</nav>") =>
  `<!doctype html><html><head><title>Button</title></head><body>${aside}<main class="x"><h1>Button</h1>` +
  `<astro-island props='{"a":"<b>"}'><p>Starts an action.</p></astro-island>${main}<script>let a = "<p>";</script></main></body></html>`;

test("a page's text is what its main element says, its scripts, markup and the shared sidebar left out", () => {
  assert.equal(pageText(html("<pre>&lt;Button&gt;</pre>")), "Button Starts an action. &lt;Button&gt;");
  assert.equal(pageText(html("", "<nav>Button Badge Card</nav>")), pageText(html("")));
  assert.equal(pageText(html('<p class="other">v0.8.0</p>'), "0.8.0"), pageText(html("<p>v0.9.1</p>"), "0.9.1"));
  assert.equal(pageText("<body>No main</body>"), "");
});

test("a page is dated from history by its page, or a component's demo and source", () => {
  const root = fileURLToPath(new URL("..", import.meta.url));
  assert.deepEqual(sourcesOf("/de/components/button", root), ["src/demos/button.tsx", "../../packages/ui/src/components/button"]);
  assert.deepEqual(sourcesOf("/zh-CN/installation", root), ["src/pages/[...lang]/installation.astro"]);
  assert.deepEqual(sourcesOf("/", root), ["src/pages/[...lang]/index.astro", "src/components/ComponentGrid.tsx"]);
  assert.deepEqual(sourcesOf("/components/nothing-here", root), []);
});

test("the build fails on a page whose text changed since its date, and writing dates it today", () => {
  const root = mkdtempSync(join(tmpdir(), "kaeso-showcase-"));
  try {
    const pages = { "/": html("<p>Components</p>"), "/de/components/button": html("<p>Startet eine Aktion.</p>") };
    const options = { root, addresses: Object.keys(pages), htmlOf: (address) => pages[address], version: "0.8.0" };
    assert.deepEqual(datePages(options).problems, ["lastmod.json is missing; run `pnpm --filter kaeso-showcase lastmod`"]);
    datePages({ ...options, mode: "write", now: new Date("2026-11-21T09:00:00Z") });
    assert.deepEqual(datePages(options).problems, []);
    pages["/de/components/button"] = html("<p>Startet eine Aktion, sofort.</p>");
    assert.deepEqual(datePages(options).problems, [
      "/de/components/button changed since 2026-11-21, the date lastmod.json gives it",
      "run `pnpm --filter kaeso-showcase lastmod` to date them",
    ]);
    const { manifest } = datePages({ ...options, mode: "write", now: new Date("2026-12-10T09:00:00Z") });
    assert.deepEqual(Object.fromEntries(Object.entries(manifest).map(([page, entry]) => [page, entry.date])), {
      "/": "2026-11-21",
      "/de/components/button": "2026-12-10",
    });
    assert.match(readFileSync(join(root, "lastmod.json"), "utf8"), /^\{\n {2}"\/": \{ "hash": "[\w-]{22}", "date": "2026-11-21" \},\n/);
    writeFileSync(join(root, "lastmod.json"), "{}\n");
    const seeded = datePages({ ...options, mode: "seed", now: new Date("2026-12-10T09:00:00Z") });
    assert.equal(seeded.manifest["/"].date, "2026-12-10");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("the sitemap gives each page its date", () => {
  const xml = sitemapXml("https://ui.kaeso.app", ["/components/button", "/de/components/button"], {
    "/components/button": { hash: "a", date: "2026-11-21" },
  });
  assert.match(xml, /<loc>https:\/\/ui\.kaeso\.app\/components\/button<\/loc>\n {4}<lastmod>2026-11-21<\/lastmod>/);
  assert.doesNotMatch(xml, /de\/components\/button<\/loc>\n {4}<lastmod>/);
});
