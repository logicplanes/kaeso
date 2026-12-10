import { expect, test } from "./support";

const SITE = "https://docs.kaeso.app";

async function sitemapPaths(request: import("@playwright/test").APIRequestContext): Promise<string[]> {
  const sitemap = await (await request.get("/sitemap.xml")).text();
  return [...sitemap.matchAll(/<loc>https:\/\/docs\.kaeso\.app([^<]*)<\/loc>/g)].map((m) => m[1] || "/");
}

test.describe("with JavaScript off, as a search engine first reads a page", () => {
  test.use({ javaScriptEnabled: false });

  test("every page in the sitemap shows its heading, its text and its links, and names itself as canonical", async ({ page, request }) => {
    const paths = await sitemapPaths(request);
    expect(paths).toHaveLength(27);
    for (const path of paths) {
      await page.goto(path);
      await expect(page.locator("h1"), path).toHaveCount(1);
      await expect(page.locator("h1"), path).toBeVisible();
      await expect(page.locator('link[rel="canonical"]'), path).toHaveAttribute("href", `${SITE}${path === "/" ? "/" : path}`);
      const text = (await page.locator("main").innerText()).replace(/\s+/g, " ");
      expect(text.length, path).toBeGreaterThan(120);
      await expect(
        page
          .getByRole("navigation", { name: /^(Documentation|Dokumentation|文档)$/ })
          .getByRole("link")
          .first(),
        path,
      ).toHaveAttribute("href", /^\//);
    }
  });

  test("a page reads as it does with JavaScript: its text, tables, code and the sidebar beside it", async ({ page }) => {
    await page.goto("/guides/keys-and-limits");
    await expect(page.getByRole("heading", { level: 1, name: "Keys and limits" })).toBeVisible();
    await expect(page.getByText("Create a key for an app and keep its spending inside a budget.")).toBeVisible();
    await expect(page.getByRole("heading", { level: 2, name: "Limits" })).toBeVisible();
    const nav = page.getByRole("navigation", { name: "Documentation" });
    await expect(nav.getByRole("link", { name: "Keys and limits" })).toHaveAttribute("aria-current", "page");
    await expect(nav.getByRole("link", { name: "Provider keys" })).toHaveAttribute("href", "/guides/provider-keys");
    expect((await nav.boundingBox())?.width).toBe(248);
    await expect(page.locator("input[type=radio]").first()).toHaveCSS("position", "fixed");
  });

  test("the German and Chinese pages are written in their languages", async ({ page }) => {
    await page.goto("/de/guides/keys-and-limits");
    await expect(page.locator("html")).toHaveAttribute("lang", "de");
    await expect(page.getByRole("heading", { level: 1, name: "Schlüssel und Limits" })).toBeVisible();
    await expect(page.getByRole("navigation", { name: "Dokumentation" })).toBeVisible();
    await page.goto("/zh-CN/guides/keys-and-limits");
    await expect(page.locator("html")).toHaveAttribute("lang", "zh-CN");
    await expect(page.getByRole("navigation", { name: "文档" })).toBeVisible();
  });

  test("each language's not-found page says so in its language", async ({ page }) => {
    for (const [path, heading] of [
      ["/404.html", "This page doesn't exist."],
      ["/de/404.html", "Diese Seite gibt es nicht."],
      ["/zh-CN/404.html", "此页面不存在。"],
    ] as const) {
      await page.goto(path);
      await expect(page.getByText(heading, { exact: true }), path).toBeVisible();
      await expect(page.locator("h1"), path).toHaveCount(1);
    }
  });
});

test("the browser takes over the page the build wrote instead of drawing it again", async ({ page }) => {
  let release: () => void = () => undefined;
  const held = new Promise<void>((resolve) => (release = resolve));
  await page.route(/\/assets\/index-[\w-]+\.js$/, async (route) => {
    await held;
    await route.continue();
  });
  await page.goto("/guides/keys-and-limits", { waitUntil: "commit" });
  await page.waitForSelector("h1");
  const heading = page.getByRole("heading", { level: 1, name: "Keys and limits" });
  await expect(heading).toBeVisible();
  await heading.evaluate((el) => el.setAttribute("data-written-by-build", ""));
  release();
  await expect(page.locator("[data-prerender-style]")).toHaveCount(0);
  await expect(page.locator("h1[data-written-by-build]")).toHaveCount(1);
  await page.getByRole("navigation", { name: "Documentation" }).getByRole("link", { name: "Provider keys" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Provider keys" })).toBeVisible();
  await expect(page).toHaveURL("/guides/provider-keys");
});

test("a page whose code can't load stays the page the build wrote", async ({ page, browserErrors }) => {
  let refused = 0;
  await page.route(/\/assets\/keys-and-limits-[\w-]+\.js$/, (route) => {
    refused++;
    return route.fulfill({ status: 404, body: "" });
  });
  await page.goto("/guides/keys-and-limits", { waitUntil: "commit" });
  await page.waitForLoadState("networkidle");
  expect(refused).toBeGreaterThan(0);
  await expect(page.getByRole("heading", { level: 1, name: "Keys and limits" })).toBeVisible();
  await expect(page.getByText("Create a key for an app and keep its spending inside a budget.")).toBeVisible();
  await expect(page.getByText("This page couldn't load")).toHaveCount(0);
  browserErrors.splice(0);
});
