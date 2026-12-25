import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { datePages, pageText } from "./lastmod.mjs";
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

test("a release writes its day for the pages whose text changed; any other build says today for them and writes nothing", () => {
  const root = mkdtempSync(join(tmpdir(), "kaeso-showcase-"));
  const file = join(root, "lastmod.json");
  try {
    const pages = { "/": html("<p>Components of 1.4.0</p>"), "/de/components/button": html("<p>Startet eine Aktion.</p>") };
    const options = { root, addresses: Object.keys(pages), htmlOf: (address) => pages[address], version: "1.4.0", now: new Date("2026-12-10T09:00:00Z") };
    assert.deepEqual(datePages(options), {}, "without the file no page has a date, which the site's check refuses");
    writeFileSync(file, "{}\n");
    assert.deepEqual(datePages({ ...options, release: "2026-11-21" }), { "/": "2026-11-21", "/de/components/button": "2026-11-21" });
    const released = readFileSync(file, "utf8");
    assert.match(released, /^\{\n {2}"\/": \{ "hash": "[\w-]{22}", "date": "2026-11-21" \},\n/);
    pages["/de/components/button"] = html("<p>Startet eine Aktion, sofort.</p>");
    assert.deepEqual(datePages(options), { "/": "2026-11-21", "/de/components/button": "2026-12-10" });
    assert.equal(readFileSync(file, "utf8"), released);
    pages["/"] = html("<p>Components of 1.5.0</p>");
    const next = { ...options, version: "1.5.0" };
    assert.deepEqual(datePages({ ...next, release: "2026-12-14" }), { "/": "2026-11-21", "/de/components/button": "2026-12-14" });
    assert.deepEqual(datePages({ ...next, now: new Date("2026-12-20T09:00:00Z") }), { "/": "2026-11-21", "/de/components/button": "2026-12-14" });
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("the sitemap gives each page its date", () => {
  const xml = sitemapXml("https://ui.kaeso.app", ["/components/button", "/de/components/button"], { "/components/button": "2026-11-21" });
  assert.match(xml, /<loc>https:\/\/ui\.kaeso\.app\/components\/button<\/loc>\n {4}<lastmod>2026-11-21<\/lastmod>/);
  assert.doesNotMatch(xml, /de\/components\/button<\/loc>\n {4}<lastmod>/);
});
