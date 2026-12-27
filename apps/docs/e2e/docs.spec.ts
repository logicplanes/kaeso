import AxeBuilder from "@axe-core/playwright";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { today, type Lastmod } from "../../../scripts/lastmod.mjs";
import { EDIT_BASE, FIXTURES } from "../playwright.config";
import { expect, test } from "./support";

test("the home page renders its title, description and text", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1, name: "Kaeso documentation" })).toBeVisible();
  await expect(page.getByText("Fixture pages for the end-to-end suite and the visual review.")).toBeVisible();
  await expect(page).toHaveTitle("Kaeso documentation");
  await expect(page.getByRole("navigation", { name: "Documentation" }).getByRole("link", { name: "Introduction" })).toHaveAttribute("aria-current", "page");
});

test("pages show the version of the release they were built from, in every language", async ({ page }) => {
  const { version } = JSON.parse(readFileSync(new URL("../../../package.json", import.meta.url), "utf8")) as { version: string };
  await page.goto("/");
  await expect(page.getByText(`They describe Kaeso ${version}.`)).toBeVisible();
  await page.goto("/de");
  await expect(page.getByText(`Sie beschreiben Kaeso ${version}.`)).toBeVisible();
  await page.goto("/zh-CN");
  await expect(page.getByText(`它们描述的是 Kaeso ${version}。`)).toBeVisible();
  await expect(page.getByText("{{version}}")).toHaveCount(0);
});

test("every page is built with its own title, description and alternates", async ({ request }) => {
  const html = await (await request.get("/guides/keys-and-limits")).text();
  expect(html).toContain("<title>Keys and limits · Kaeso documentation</title>");
  expect(html).toContain('<meta name="description" content="Create a key for an app and keep its spending inside a budget." />');
  expect(html).toContain('<link rel="canonical" href="https://docs.kaeso.app/guides/keys-and-limits" />');
  expect(html).toContain('<link rel="alternate" hreflang="de" href="https://docs.kaeso.app/de/guides/keys-and-limits" />');
  const german = await (await request.get("/de/guides/keys-and-limits")).text();
  expect(german).toContain('<html lang="de">');
  expect(german).toContain("<title>Schlüssel und Limits · Kaeso-Dokumentation</title>");
  const sitemap = await (await request.get("/sitemap.xml")).text();
  const english = [
    "/",
    "/guides",
    "/guides/keys-and-limits",
    "/guides/provider-keys",
    "/guides/first-request",
    "/reference",
    "/reference/platform-api",
    "/reference/platform-api/keys",
    "/reference/models",
  ];
  const locs = [...sitemap.matchAll(/<loc>https:\/\/docs\.kaeso\.app([^<]*)<\/loc>/g)].map((m) => m[1] || "/");
  expect(locs.filter((l) => !/^\/(de|zh-CN)(\/|$)/.test(l))).toEqual(english);
  expect(locs).toHaveLength(english.length * 3);
  const manifest = JSON.parse(readFileSync(new URL("fixtures/lastmod.json", import.meta.url), "utf8")) as Lastmod;
  const lastmods = [...sitemap.matchAll(/<loc>https:\/\/docs\.kaeso\.app([^<]*)<\/loc>\s*<lastmod>([^<]*)<\/lastmod>/g)].map((m) => [m[1] || "/", m[2]]);
  expect(lastmods.map(([page]) => page)).toEqual(locs);
  // A fixture page changed since the file was written has the day of the build.
  for (const [page = "", date] of lastmods) expect([manifest[page]?.date, today()], page).toContain(date);
});

test("the build passes the site check: every page in the sitemap, with its alternates and link previews", () => {
  const docs = fileURLToPath(new URL("..", import.meta.url));
  const out = execFileSync("node", ["../../scripts/check-site.mjs", "dist-e2e", "https://docs.kaeso.app", "--lastmod"], { cwd: docs, encoding: "utf8" });
  expect(out).toMatch(/^site: 27 pages, all 27 in sitemap\.xml/);
});

test("a page names its language, its preview image and what it is", async ({ request }) => {
  const html = await (await request.get("/zh-CN/guides/keys-and-limits")).text();
  for (const tag of [
    '<meta property="og:url" content="https://docs.kaeso.app/zh-CN/guides/keys-and-limits" />',
    '<meta property="og:locale" content="zh_CN" />',
    '<meta property="og:locale:alternate" content="en_US" />',
    '<meta property="og:locale:alternate" content="de_DE" />',
    '<meta property="og:image" content="https://docs.kaeso.app/og.png" />',
    '<meta property="og:type" content="website" />',
    '<meta name="twitter:card" content="summary_large_image" />',
    '<link rel="alternate" hreflang="x-default" href="https://docs.kaeso.app/guides/keys-and-limits" />',
  ])
    expect(html).toContain(tag);
  const data = JSON.parse(/<script type="application\/ld\+json">(.*?)<\/script>/.exec(html)?.[1] ?? "{}");
  expect(data).toMatchObject({ "@type": "TechArticle", inLanguage: "zh-CN", url: "https://docs.kaeso.app/zh-CN/guides/keys-and-limits" });
  expect(html).not.toContain("noindex");
  for (const path of ["/404.html", "/de/404.html", "/zh-CN/404.html"]) {
    const notFound = await (await request.get(path)).text();
    expect(notFound).toContain('<meta name="robots" content="noindex" />');
    expect(notFound).not.toContain('rel="canonical"');
  }
  const png = Buffer.from(await (await request.get("/og.png")).body());
  expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([1200, 630]);
  expect(await (await request.get("/robots.txt")).text()).toContain("Sitemap: https://docs.kaeso.app/sitemap.xml");
  expect(((await (await request.get("/site.webmanifest")).json()) as { name: string }).name).toBe("Kaeso documentation");
});

test("the sidebar opens pages in place, with their title and contents", async ({ page }) => {
  await page.goto("/");
  const nav = page.getByRole("navigation", { name: "Documentation" });
  await expect(nav.getByRole("link", { name: "Keys and limits" })).toBeHidden();
  await nav.getByRole("button", { name: "Guides" }).click();
  await nav.getByRole("link", { name: "Keys and limits" }).click();
  await expect(page).toHaveURL("/guides/keys-and-limits");
  await expect(page.getByRole("heading", { level: 1, name: "Keys and limits" })).toBeVisible();
  await expect(page).toHaveTitle("Keys and limits · Kaeso documentation");
  await expect(nav.getByRole("link", { name: "Keys and limits" })).toHaveAttribute("aria-current", "page");
  const toc = page.getByRole("navigation", { name: "On this page" });
  await expect(toc.getByRole("link")).toHaveText(["Create a key", "From an SDK", "Limits", "Rate limits", "Budgets", "Checklist", "Notes", "Next steps"]);
  await expect(page.getByRole("heading", { name: "Keys and limits" })).toHaveCount(1);
});

test("the sidebar opens the group of the page you're on, and closes the one you left once you come from elsewhere", async ({ page }) => {
  await page.goto("/reference/models");
  const nav = page.getByRole("navigation", { name: "Documentation" });
  await expect(nav.getByRole("button", { name: "Reference" })).toHaveAttribute("aria-expanded", "true");
  await expect(nav.getByRole("button", { name: "Guides" })).toHaveAttribute("aria-expanded", "false");
  await nav.getByRole("button", { name: "Guides" }).click();
  await nav.getByRole("link", { name: "Keys and limits" }).click();
  await expect(page).toHaveURL("/guides/keys-and-limits");
  await expect(nav.getByRole("button", { name: "Reference" })).toHaveAttribute("aria-expanded", "true");
  await page.getByRole("link", { name: /^Next: / }).click();
  await expect(page).toHaveURL("/guides/provider-keys");
  await expect(nav.getByRole("button", { name: "Reference" })).toHaveAttribute("aria-expanded", "false");
  await page.reload();
  await expect(nav.getByRole("button", { name: "Guides" })).toHaveAttribute("aria-expanded", "true");
});

test("from 1280 px the page's contents stand beside the text, scrolling by themselves when they are taller than the window", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 360 });
  await page.goto("/guides/keys-and-limits");
  const toc = page.getByRole("navigation", { name: "On this page" });
  await expect(toc).toBeVisible();
  const list = toc.getByRole("list");
  const box = await list.evaluate((el) => ({ scrolls: el.scrollHeight > el.clientHeight, bottom: el.getBoundingClientRect().bottom }));
  expect(box.scrolls).toBe(true);
  expect(box.bottom).toBeLessThanOrEqual(360);
  await page.getByRole("heading", { level: 2, name: "Next steps" }).evaluate((el) => el.scrollIntoView({ block: "start" }));
  await expect(toc.getByRole("link", { name: "Next steps" })).toHaveAttribute("aria-current", "location");
  await expect(toc.getByRole("link", { name: "Next steps" })).toBeInViewport();
});

test("a relative link between two Markdown files opens the page at its heading", async ({ page }) => {
  await page.goto("/guides/provider-keys");
  await page.getByRole("link", { name: "rate limits" }).click();
  await expect(page).toHaveURL("/guides/keys-and-limits#rate-limits");
  await expect(page.getByRole("heading", { level: 3, name: "Rate limits" })).toBeInViewport();
});

test("a link to a heading opens there on first load too", async ({ page }) => {
  await page.goto("/guides/keys-and-limits#checklist");
  await expect(page.getByRole("heading", { level: 2, name: "Checklist" })).toBeInViewport();
});

for (const [path, meta] of [
  ["/reference/models", "models.refresh · duration · default 1h"],
  ["/de/reference/models", "models.refresh · Dauer · Standard 1h"],
  ["/zh-CN/reference/models", "models.refresh · 时长 · 默认 1h"],
] as const) {
  test(`a reference page's parameter entries show each name in mono, its facts and its description, and link to themselves at ${path}`, async ({ page }) => {
    await page.goto(`${path}#kaeso_model_refresh`);
    const name = page.getByRole("heading", { level: 4, name: "KAESO_MODEL_REFRESH" });
    await expect(name).toBeInViewport();
    expect(await name.evaluate((el) => getComputedStyle(el).fontFamily)).toMatch(/Geist Mono/);
    await expect(name.getByRole("link")).toHaveAttribute("href", "#kaeso_model_refresh");
    const facts = page.getByText(meta, { exact: true });
    await expect(facts).toBeVisible();
    const [top, below] = await Promise.all([name.boundingBox(), facts.boundingBox()]);
    expect(below && top && below.y >= top.y - 4).toBe(true);
    await expect(
      page.getByRole("navigation", { name: /On this page|Auf dieser Seite|本页内容/ }).getByRole("link", { name: "KAESO_MODEL_REFRESH" }),
    ).toHaveCount(0);
  });
}

test("the sidebar's changelog leads to kaeso.app in the page's language", async ({ page }) => {
  for (const [path, name, href] of [
    ["/", "Changelog", "https://kaeso.app/changelog"],
    ["/de", "Änderungen", "https://kaeso.app/de/changelog"],
    ["/zh-CN", "更新日志", "https://kaeso.app/zh-CN/changelog"],
  ] as const) {
    await page.goto(path);
    await expect(page.getByRole("link", { name, exact: true })).toHaveAttribute("href", href);
  }
  await expect(page.locator('a[href$="/changelog"]:not([href^="https://kaeso.app"])')).toHaveCount(0);
});

test("the sidebar's star link leads to Kaeso on GitHub in every language", async ({ page }) => {
  for (const [path, label] of [
    ["/", "Star on GitHub"],
    ["/de", "Stern auf GitHub"],
    ["/zh-CN", "在 GitHub 上加星标"],
  ] as const) {
    await page.goto(path);
    const star = page.getByRole("navigation").getByRole("link", { name: new RegExp(`^${label}( [\\d.,]+[^\\d\\s]*)?$`) });
    await expect(star).toHaveAttribute("href", "https://github.com/logicplanes/kaeso");
  }
});

test("previous and next follow the sidebar", async ({ page }) => {
  await page.goto("/guides/keys-and-limits");
  const steps = page.getByRole("navigation", { name: "Previous and next page" });
  await expect(steps.getByRole("link", { name: "Previous: Guides" })).toHaveAttribute("href", "/guides");
  await steps.getByRole("link", { name: "Next: Provider keys" }).click();
  await expect(page).toHaveURL("/guides/provider-keys");
});

test("Edit on GitHub opens the page's file", async ({ page }) => {
  await page.goto("/reference/platform-api/keys");
  const edit = page.getByRole("link", { name: /Edit on GitHub/ });
  await expect(edit).toHaveAttribute("href", `${EDIT_BASE}${FIXTURES}/en/reference/platform-api/keys.md`);
  await expect(edit).toHaveAttribute("href", /^https:\/\/github\.com\/logicplanes\/kaeso\/edit\/dev\//);
  await expect(edit).toHaveAttribute("target", "_blank");
});

for (const [path, label, notice, privacy, site] of [
  ["/guides/keys-and-limits", "Legal", "Legal notice", "Privacy", "https://kaeso.app"],
  ["/de/guides/keys-and-limits", "Rechtliches", "Impressum", "Datenschutz", "https://kaeso.app/de"],
  ["/zh-CN/guides/keys-and-limits", "法律信息", "法律声明", "隐私政策", "https://kaeso.app/zh-CN"],
] as const) {
  test(`the page's foot links the legal notice and the privacy policy at ${path}`, async ({ page }) => {
    await page.goto(path);
    const legal = page.getByRole("navigation", { name: label, exact: true });
    await legal.scrollIntoViewIfNeeded();
    await expect(legal.getByRole("link", { name: new RegExp(`^${notice}`) })).toHaveAttribute("href", `${site}/impressum`);
    await expect(legal.getByRole("link", { name: new RegExp(`^${privacy}`) })).toHaveAttribute("href", `${site}/datenschutz`);
    await expect(legal).toBeVisible();
  });
}

test("search finds pages and headings, and says when nothing matches", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Search" }).click();
  const input = page.getByPlaceholder("Search the documentation");
  await expect(input).toBeFocused();
  await input.fill("rate");
  await expect(page.getByRole("option", { name: /Rate limits/ })).toBeVisible();
  await expect(page.getByRole("dialog")).not.toContainText(/(Pages|On pages|Also mentioned on)\s*\d/);
  await page.getByRole("option", { name: /Rate limits/ }).click();
  await expect(page).toHaveURL("/guides/keys-and-limits#rate-limits");
  await expect(page.getByRole("heading", { level: 3, name: "Rate limits" })).toBeInViewport();

  await page.keyboard.press("ControlOrMeta+k");
  await input.fill("zzzqx");
  await expect(page.getByText("Nothing matches. Try another word.")).toBeVisible();
  await input.fill("alias");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL("/reference/models");
});

test("a search result names its page and shows a line of the text that matched, the searched words marked", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.keyboard.press("ControlOrMeta+k");
  await page.getByPlaceholder("Search the documentation").fill("rate limit");
  const result = page.getByRole("option", { name: /^Rate limits ?, Keys and limits ?, A request over a rate limit/ });
  await expect(result).toBeVisible();
  const marked = await result.locator("[data-found]").allTextContents();
  expect(marked.map((m) => m.toLowerCase())).toEqual(expect.arrayContaining(["rate", "limit"]));
  const lines = await result.evaluate((el) => [...el.querySelectorAll(".truncate")].map((line) => line.getBoundingClientRect().top));
  expect(lines.at(-1)).toBeGreaterThan(lines[0] ?? 0);
});

for (const [path, name] of [
  ["/", "KAESO_MODEL_REFRESH"],
  ["/zh-CN", "KAESO_MODEL_REFRESH"],
] as const) {
  test(`the search finds a parameter entry by its name and opens the page at it, at ${path}`, async ({ page }) => {
    await page.goto(path);
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await page.keyboard.press("ControlOrMeta+k");
    await page.getByPlaceholder(/Search the documentation|搜索文档/).fill(name.toLowerCase());
    await page.getByRole("option", { name: new RegExp(`^${name}`) }).click();
    await expect(page).toHaveURL(new RegExp(`/reference/models#${name.toLowerCase()}$`));
    await expect(page.getByRole("heading", { level: 4, name })).toBeInViewport();
  });
}

test("a page loads the search's index only once someone reaches for the search", async ({ page }) => {
  const indexes: string[] = [];
  page.on("response", async (r) => {
    if (!r.url().endsWith(".js")) return;
    const body = await r.text().catch(() => "");
    if (/^var \w+=\[\{path:/.test(body) && body.includes("sections:[")) indexes.push(r.url());
  });
  await page.goto("/guides/keys-and-limits");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.waitForTimeout(2500);
  expect(indexes).toEqual([]);
  await page.getByRole("button", { name: "Search" }).hover();
  await expect.poll(() => indexes.length).toBe(1);
});

test("what is typed right after ⌘K, before the search has loaded, becomes its query", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.keyboard.press("ControlOrMeta+k");
  await page.keyboard.type("alias");
  await expect(page.getByPlaceholder("Search the documentation")).toHaveValue("alias");
  await expect(page.getByRole("option", { name: /^Aliases/ })).toBeVisible();
});

test("nothing typed after ⌘K is lost while the search's code is held back, while its field waits for focus and after", async ({ page }) => {
  await page.addInitScript(() => {
    const focus = HTMLElement.prototype.focus;
    const waiting: (() => void)[] = [];
    let holding = true;
    HTMLElement.prototype.focus = function (this: HTMLElement, options?: FocusOptions) {
      if (holding && this.hasAttribute("data-palette-input")) waiting.push(() => focus.call(this, options));
      else focus.call(this, options);
    };
    Object.assign(window, {
      releaseFocus: () => {
        holding = false;
        for (const run of waiting.splice(0)) run();
      },
    });
  });
  let releaseCode: () => void = () => undefined;
  const held = new Promise<void>((resolve) => (releaseCode = resolve));
  await page.route(/\/assets\/search-[^/]+\.js$/, async (route) => {
    await held;
    await route.continue();
  });
  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.keyboard.press("ControlOrMeta+k");
  await page.keyboard.type("al");
  await expect(page.getByPlaceholder("Search the documentation")).toHaveCount(0);
  releaseCode();
  const input = page.getByPlaceholder("Search the documentation");
  await expect(input).toBeVisible();
  await expect(input).not.toBeFocused();
  await page.keyboard.type("ia");
  await expect(input).toHaveValue("alia");
  await page.evaluate(() => (window as unknown as { releaseFocus: () => void }).releaseFocus());
  await expect(input).toBeFocused();
  await page.keyboard.type("ses");
  await expect(input).toHaveValue("aliases");
  await expect(page.getByRole("option", { name: /^Aliases/ })).toBeVisible();
});

test("the theme switches and stays switched", async ({ page }) => {
  await page.goto("/");
  const theme = page.getByRole("radiogroup", { name: "Theme" });
  await expect(theme.getByRole("radio", { name: "System" })).toBeChecked();
  await theme.getByRole("radio", { name: "Dark" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await expect(theme.getByRole("radio", { name: "Dark" })).toBeChecked();
  await theme.getByRole("radio", { name: "System" }).click();
  await expect(page.locator("html")).not.toHaveAttribute("data-theme");
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 375, height: 812 }, hasTouch: true, isMobile: true });

  test("code wraps to the screen instead of scrolling sideways, its wrapped parts indented", async ({ page }) => {
    await page.goto("/guides/keys-and-limits");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    const blocks = page.locator("article pre");
    expect(await blocks.count()).toBeGreaterThan(0);
    for (const pre of await blocks.all()) {
      const region = pre.locator("xpath=..");
      expect(await region.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
    }
    const indent = await blocks
      .first()
      .locator("code > span > span")
      .first()
      .evaluate((el) => getComputedStyle(el).textIndent);
    expect(indent).toBe("-16px");
  });

  test("a line of code that fits the screen stays on one line, a word alone on it included", async ({ page }) => {
    await page.goto("/guides/keys-and-limits");
    const lines = page.locator("article pre").locator("code > span");
    await expect(lines.first()).toBeVisible();
    // Measured in the code's own font, not the fallback it swaps from.
    await page.evaluate(() => document.fonts.ready);
    const found = await lines.evaluateAll((all) => {
      const ruler = document.createElement("canvas").getContext("2d");
      if (!ruler) return [];
      return all
        .filter((line) => line.checkVisibility())
        .map((line) => {
          const cs = getComputedStyle(line);
          ruler.font = `${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
          const room = line.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
          const fits = ruler.measureText(line.textContent ?? "").width <= room - 1;
          return { text: line.textContent, fits, lines: Math.round(line.getBoundingClientRect().height / parseFloat(cs.lineHeight)) };
        });
    });
    // Without lines too long for a phone the measure could be off unnoticed; `request,` is a word alone on its line.
    expect(found.some((l) => l.fits) && found.some((l) => !l.fits)).toBe(true);
    expect(found.map((l) => l.text)).toContain("  request,");
    for (const line of found.filter((l) => l.fits)) expect(line, line.text ?? "").toMatchObject({ lines: 1 });
  });

  test("the navigation is a sheet that closes when a page opens", async ({ page }) => {
    await page.goto("/guides/keys-and-limits");
    const toggle = page.getByRole("button", { name: "Open navigation" });
    await toggle.click();
    const sheet = page.getByRole("dialog", { name: "Navigation" });
    await expect(sheet).toBeVisible();
    await expect(sheet.getByRole("radiogroup", { name: "Theme" })).toBeVisible();
    await expect(sheet.getByRole("button", { name: "Language: English" })).toBeVisible();
    await sheet.getByRole("button", { name: "Reference" }).click();
    await sheet.getByRole("link", { name: "Models" }).click();
    await expect(page).toHaveURL("/reference/models");
    await expect(sheet).toBeHidden();
    await expect(page.getByRole("heading", { level: 1, name: "Models" })).toBeVisible();
  });

  test("the menu fills the screen, shows the current page's group in one column and finds pages by their name", async ({ page }) => {
    await page.goto("/reference/platform-api/keys");
    const toggle = page.getByRole("button", { name: "Open navigation" });
    const button = await toggle.boundingBox();
    await toggle.tap();
    const menu = page.getByRole("dialog", { name: "Navigation" });
    expect(await menu.boundingBox()).toEqual({ x: 0, y: 0, width: 375, height: 812 });
    expect(await menu.getByRole("button", { name: "Close navigation" }).boundingBox()).toEqual(button);
    await expect(menu.getByRole("button", { name: "Reference" })).toHaveAttribute("aria-expanded", "true");
    await expect(menu.getByRole("button", { name: "Guides" })).toHaveAttribute("aria-expanded", "false");
    await expect(menu.getByRole("link", { name: "Keys", exact: true })).toHaveAttribute("aria-current", "page");
    const lefts = await menu.locator('[role=group][aria-label="Reference"] li').evaluateAll((all) => all.map((li) => li.getBoundingClientRect().left));
    expect(new Set(lefts).size).toBe(1);

    const field = menu.getByRole("searchbox", { name: "Find a page" });
    await expect(field).not.toBeFocused();
    await field.fill("keys");
    await expect(menu.getByRole("link", { name: "Provider keys" })).toBeVisible();
    await field.press("Enter");
    await expect(page).toHaveURL("/reference/platform-api/keys");
    await expect(menu).toBeHidden();
  });

  test("until its code has come the menu shows a line with the way out, and going back closes it", async ({ page }) => {
    let go!: () => void;
    const held = new Promise<void>((resolve) => (go = resolve));
    await page.route(/\/phone-menu-[\w-]+\.js$/, async (route) => {
      await held;
      await route.continue();
    });
    await page.goto("/guides/keys-and-limits");
    await page.getByRole("link", { name: "Kaeso documentation home" }).first().tap();
    await expect(page).toHaveURL("/");
    const toggle = page.getByRole("button", { name: "Open navigation" });
    const button = await toggle.boundingBox();
    await toggle.tap();
    const menu = page.getByRole("dialog", { name: "Navigation" });
    const close = menu.getByRole("button", { name: "Close navigation" });
    expect(await close.boundingBox()).toEqual(button);
    await close.tap();
    await expect(menu).toBeHidden();
    await toggle.tap();
    go();
    await expect(menu.getByRole("searchbox")).toBeVisible();
    await page.goBack();
    await expect(page).toHaveURL("/guides/keys-and-limits");
    await expect(menu).toBeHidden();
  });

  for (const [path, search, navigation, placeholder, query, option] of [
    ["/", "Search", "Open navigation", "Search the documentation", "alias", /^Aliases/],
    ["/de", "Suchen", "Navigation öffnen", "Dokumentation durchsuchen", "Anbieter", /^Anbieter-Schlüssel/],
    ["/zh-CN", "搜索", "打开导航", "搜索文档", "密钥", /^服务商密钥/],
  ] as const) {
    test(`the search opens from the header at ${path}, beside the navigation toggle`, async ({ page }) => {
      await page.goto(path);
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      const bar = page.getByRole("banner");
      const button = bar.getByRole("button", { name: search, exact: true });
      await expect(button).toBeVisible();
      await expect(button).toHaveAttribute("aria-haspopup", "dialog");
      const [own, toggle] = [await button.boundingBox(), await bar.getByRole("button", { name: navigation }).boundingBox()];
      expect(own && toggle && own.x + own.width <= toggle.x && own.y === toggle.y).toBe(true);
      await button.click();
      const input = page.getByPlaceholder(placeholder);
      await expect(input).toBeFocused();
      await input.fill(query);
      await page.getByRole("option", { name: option }).first().click();
      await expect(input).toBeHidden();
      await expect(page.getByRole("heading", { level: 1 })).not.toHaveText(/^Kaeso/);
    });
  }

  for (const [path, contents, heading] of [
    ["/guides/keys-and-limits", "On this page", "Rate limits"],
    ["/de/guides/keys-and-limits", "Auf dieser Seite", "Ratenlimits"],
    ["/zh-CN/guides/keys-and-limits", "本页内容", "速率限制"],
  ] as const) {
    test(`a page's contents fold under its description, and open at a heading from there, at ${path}`, async ({ page }) => {
      await page.goto(path);
      const toc = page.getByRole("navigation", { name: contents });
      const title = toc.getByRole("button", { name: contents });
      await expect(title).toHaveAttribute("aria-expanded", "false");
      const [description, folded] = [await page.locator("header p").boundingBox(), await title.boundingBox()];
      expect(description && folded && folded.y > description.y).toBe(true);
      await title.click();
      await toc.getByRole("link", { name: heading }).click();
      await expect(page.getByRole("heading", { level: 3, name: heading })).toBeInViewport();
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
    });
  }

  test("⌘K still opens the search on a phone", async ({ page }) => {
    await page.goto("/guides");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await page.keyboard.press("ControlOrMeta+k");
    await expect(page.getByPlaceholder("Search the documentation")).toBeFocused();
  });

  test("the search field is large enough that focusing it does not zoom the page", async ({ page }) => {
    await page.goto("/guides");
    await page.getByRole("banner").getByRole("button", { name: "Search", exact: true }).tap();
    const input = page.getByPlaceholder("Search the documentation");
    await expect(input).toBeFocused();
    await expect(input).toHaveCSS("font-size", "16px");
  });

  for (const theme of ["light", "dark"] as const) {
    test(`the header passes axe in the ${theme} theme`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme });
      await page.goto("/de/guides");
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      const results = await new AxeBuilder({ page }).include("header").withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
      expect(results.violations.map((v) => v.id)).toEqual([]);
    });
  }

  test("a table of three or more columns shows each row as an entry with its labels, and the page never scrolls sideways", async ({ page }) => {
    await page.goto("/guides/keys-and-limits");
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
    const name = "Table: Level, Requests per minute, Tokens per day, Spend per month, Applies to";
    await expect(page.getByRole("region", { name })).toBeHidden();
    const rows = page.getByRole("list", { name }).getByRole("listitem");
    await expect(rows).toHaveCount(3);
    await expect(rows.first()).toContainText("Project");
    await expect(rows.first()).toHaveText(
      "ProjectRequests per minute 1,200Tokens per day 40,000,000Spend per month $2,500.00Applies toEvery member and key of the project",
    );
    for (const row of await rows.all()) expect(await row.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
  });

  for (const path of ["/guides", "/de/guides", "/zh-CN/guides", "/guides/keys-and-limits", "/de/guides/keys-and-limits", "/zh-CN/reference/models"]) {
    test(`no word in a table at ${path} breaks inside itself, and the page never scrolls sideways`, async ({ page }) => {
      await page.goto(path);
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      const split = await page.locator("article table").evaluateAll((tables) => {
        const broken: string[] = [];
        const han = /\p{Script=Han}/u;
        for (const table of tables) {
          const walker = document.createTreeWalker(table, NodeFilter.SHOW_TEXT);
          for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            for (const word of (node.nodeValue ?? "").matchAll(/[\p{L}\p{N}]+/gu)) {
              if (han.test(word[0])) continue;
              const range = document.createRange();
              range.setStart(node, word.index);
              range.setEnd(node, word.index + word[0].length);
              const lines = new Set([...range.getClientRects()].filter((r) => r.width > 0).map((r) => Math.round(r.top)));
              if (lines.size > 1) broken.push(word[0]);
            }
          }
        }
        return broken;
      });
      expect(split).toEqual([]);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
    });
  }

  for (const path of ["/guides", "/de/guides", "/zh-CN/guides"]) {
    test(`the pages a table at ${path} links to stay on one line each`, async ({ page }) => {
      await page.goto(path);
      const links = page.locator("article tbody tr td:first-child a");
      await expect(links).toHaveCount(2);
      for (const link of await links.all()) {
        const { height, line } = await link.evaluate((el) => ({
          height: el.getBoundingClientRect().height,
          line: parseFloat(getComputedStyle(el).lineHeight),
        }));
        expect(height).toBeLessThanOrEqual(line);
      }
      const region = page.getByRole("region", { name: /Table|Tabelle|表格/ });
      expect(await region.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
    });
  }

  for (const [path, previous, next] of [
    ["/guides/keys-and-limits", "Previous: Guides", "Next: Provider keys"],
    ["/de/guides/keys-and-limits", "Zurück: Anleitungen", "Weiter: Anbieter-Schlüssel"],
    ["/zh-CN/guides/keys-and-limits", "上一页：指南", "下一页：服务商密钥"],
  ] as const) {
    test(`previous and next are plates on the page's edges with their label above the title at ${path}`, async ({ page }) => {
      await page.goto(path);
      for (const [name, edge] of [
        [previous, "left"],
        [next, "right"],
      ] as const) {
        const link = page.getByRole("link", { name, exact: true });
        await expect(link).toBeVisible();
        const box = await link.evaluate((el, side) => {
          const [label, title] = [...el.children].map((c) => c.getBoundingClientRect());
          const plate = el.getBoundingClientRect();
          const nav = el.closest("nav")?.getBoundingClientRect();
          return {
            stacked: !!label && !!title && label.bottom <= title.top,
            aligned: !!nav && !!label && !!title && Math.abs(label[side] - title[side]) < 1 && Math.abs(plate[side] - nav[side]) < 1,
          };
        }, edge);
        expect(box).toEqual({ stacked: true, aligned: true });
      }
    });
  }
});

test.describe("languages", () => {
  test("the language menu opens the same page in another language, which the next visit remembers", async ({ page }) => {
    await page.goto("/guides/keys-and-limits");
    await page.getByRole("button", { name: "Language: English" }).click();
    await expect(page.getByRole("menuitemradio", { name: "English" })).toHaveAttribute("aria-checked", "true");
    await page.getByRole("menuitemradio", { name: "Deutsch" }).click();
    await expect(page).toHaveURL("/de/guides/keys-and-limits");
    await expect(page.getByRole("heading", { level: 1, name: "Schlüssel und Limits" })).toBeVisible();
    await expect(page.locator("html")).toHaveAttribute("lang", "de");
    await expect(page).toHaveTitle("Schlüssel und Limits · Kaeso-Dokumentation");
    await page.goto("/reference/models");
    await expect(page).toHaveURL("/de/reference/models");
    await page.getByRole("button", { name: "Sprache" }).click();
    await expect(page.getByRole("menuitemradio", { name: "Deutsch" })).toHaveAttribute("aria-checked", "true");
    await page.getByRole("menuitemradio", { name: "简体中文" }).click();
    await expect(page).toHaveURL("/zh-CN/reference/models");
    await expect(page.getByRole("navigation", { name: "文档" })).toBeVisible();
  });

  test.describe("for a browser in German", () => {
    test.use({ locale: "de-DE" });

    test("the first visit follows the browser's language", async ({ page }) => {
      await page.goto("/guides/provider-keys");
      await expect(page).toHaveURL("/de/guides/provider-keys");
      await expect(page.getByRole("navigation", { name: "Dokumentation" }).getByRole("link", { name: "Anbieter-Schlüssel" })).toHaveAttribute(
        "aria-current",
        "page",
      );
    });

    test("an address with a query and a heading keeps both in German", async ({ page }) => {
      await page.goto("/guides/keys-and-limits?from=mail#limits");
      await expect(page).toHaveURL("/de/guides/keys-and-limits?from=mail#limits");
      await expect(page.getByRole("heading", { level: 2, name: "Limits" })).toBeInViewport();
    });
  });
});

test("an address without a page says so inside the frame", async ({ page }) => {
  await page.goto("/guides/nothing-here");
  await expect(page.getByText("This page doesn't exist.")).toBeVisible();
  await expect(page).toHaveTitle("Not found · Kaeso documentation");
  await page.getByRole("link", { name: "Go to the start" }).click();
  await expect(page).toHaveURL("/");
});

test.describe("tables and inline code", () => {
  const MODELS = ["/reference/models", "/de/reference/models", "/zh-CN/reference/models"];
  const WIDTHS = [320, 344, 375, 392, 414, 480, 1440];

  for (const path of MODELS) {
    for (const width of [375, 1440]) {
      test(`a table that fits does not scroll or show a scrollbar at ${path}, ${width} px wide`, async ({ page }) => {
        await page.setViewportSize({ width, height: 900 });
        await page.goto(path);
        const region = page.getByRole("region", { name: /Table|Tabelle|表格/ });
        await expect(region).toBeVisible();
        const state = await region.evaluate((el) => {
          el.scrollTop = 40;
          el.scrollLeft = 40;
          const style = getComputedStyle(el);
          return {
            width: [el.scrollWidth, el.clientWidth],
            height: [el.scrollHeight, el.clientHeight],
            top: el.scrollTop,
            left: el.scrollLeft,
            overflowY: style.overflowY,
            bars: el.parentElement?.querySelectorAll("[data-orientation]").length ?? 0,
          };
        });
        expect(state.width[0]).toBe(state.width[1]);
        expect(state.height[0]).toBe(state.height[1]);
        expect([state.top, state.left, state.overflowY, state.bars]).toEqual([0, 0, "hidden", 0]);
        await expect(region).toHaveAttribute("tabindex", "-1");
      });
    }
  }

  test("from a tablet's width a table of many columns is a table again, which never scrolls up and down", async ({ page }) => {
    await page.setViewportSize({ width: 640, height: 900 });
    await page.goto("/guides/keys-and-limits");
    await expect(page.getByRole("list", { name: /^Table: Level/ })).toBeHidden();
    const region = page.getByRole("region", { name: /^Table: Level/ });
    await region.scrollIntoViewIfNeeded();
    await expect(region.getByRole("columnheader")).toHaveText(["Level", "Requests per minute", "Tokens per day", "Spend per month", "Applies to"]);
    const state = await region.evaluate((el) => {
      el.scrollTop = 40;
      return { top: el.scrollTop, overflowY: getComputedStyle(el).overflowY, tall: el.scrollHeight - el.clientHeight };
    });
    expect(state).toEqual({ top: 0, overflowY: "hidden", tall: 0 });
  });

  for (const path of MODELS) {
    test(`a code chip stays whole and hugs the punctuation after it, which never starts a line, at ${path}`, async ({ page }) => {
      await page.goto(path);
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      await page.evaluate(() => document.fonts.ready);
      for (const width of WIDTHS) {
        await page.setViewportSize({ width, height: 900 });
        const found = await page.locator("article code").evaluateAll((chips) => {
          const punctuation = /^[,.;:!?)\]、。，；：！？）]/;
          const loose: string[] = [];
          const detached: string[] = [];
          const margins: string[] = [];
          const split: string[] = [];
          let followed = 0;
          for (const chip of chips) {
            const style = getComputedStyle(chip);
            if ((chip.textContent ?? "").length <= 16 && chip.getClientRects().length > 1) split.push(chip.textContent ?? "");
            if (style.marginLeft !== "0px" || style.marginRight !== "0px") margins.push(chip.textContent ?? "");
            const next = chip.nextSibling;
            if (next?.nodeType !== Node.TEXT_NODE || !punctuation.test(next.nodeValue ?? "")) continue;
            followed += 1;
            const range = document.createRange();
            range.setStart(next, 0);
            range.setEnd(next, 1);
            const mark = range.getBoundingClientRect();
            const rects = [...chip.getClientRects()];
            const last = rects[rects.length - 1];
            if (!last) continue;
            if (Math.abs(mark.left - last.right) > 0.5) detached.push(`${chip.textContent}${next.nodeValue?.[0]}`);
            if (mark.top + mark.height / 2 < last.top || mark.top + mark.height / 2 > last.bottom) loose.push(`${chip.textContent}${next.nodeValue?.[0]}`);
          }
          return { followed, detached, loose, margins, split };
        });
        expect(found.followed, `chips followed by punctuation at ${width} px`).toBeGreaterThan(0);
        expect(found, `at ${width} px`).toEqual({ followed: found.followed, detached: [], loose: [], margins: [], split: [] });
      }
    });
  }
});

test.describe("accessibility", () => {
  for (const theme of ["light", "dark"] as const) {
    test(`pages in every language pass axe in the ${theme} theme`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: theme });
      for (const path of ["/", "/guides/keys-and-limits", "/de/guides", "/de/reference/models", "/zh-CN/guides/provider-keys"]) {
        await page.goto(path);
        await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
        const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
        expect(results.violations.map((v) => `${path}: ${v.id} (${v.nodes.length})`)).toEqual([]);
      }
    });
  }
});
