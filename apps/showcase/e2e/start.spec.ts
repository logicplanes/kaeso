import { readdirSync, readFileSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";
import { guideSections } from "../scripts/guide-sections.mjs";
import { readIcons } from "../scripts/icon-list.mjs";
import { open, settle } from "./support";

const showcase = fileURLToPath(new URL("..", import.meta.url));
const { icons } = readIcons(showcase);
const scene = (page: Page) => page.getByRole("region", { name: "An example: a view built with it" });

test("the start page's place works: it filters, searches and creates a key", async ({ page }) => {
  await open(page, "/");
  const rows = scene(page).getByRole("grid", { name: "Keys" }).locator("[data-row]");
  await expect(rows).toHaveCount(5);
  await scene(page).getByRole("tab", { name: "Expired" }).click();
  await expect(rows).toHaveCount(1);
  await scene(page).getByRole("tab", { name: /^All/ }).click();
  await scene(page).getByRole("searchbox", { name: "Search keys" }).fill("checkout");
  await expect(rows).toHaveCount(2);
  await scene(page).getByRole("button", { name: "Create key" }).click();
  const dialog = page.getByRole("dialog", { name: "Create key" });
  await dialog.getByRole("button", { name: "Create key" }).click();
  await expect(dialog.getByText("Give the key a name.")).toBeVisible();
  await dialog.getByRole("textbox", { name: "Name" }).fill("Storefront");
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(rows).toHaveCount(6);
  await expect(rows.first()).toContainText("storefront");
  await expect(page.getByText("Key created")).toBeVisible();
});

test("on a phone the button that creates a key is its plus, named whole, and gets the focus back", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, "/de");
  const button = page.getByRole("region", { name: "Beispiel: eine Ansicht aus diesen Komponenten" }).getByRole("button", { name: "Schlüssel erstellen" });
  await expect(button).toHaveCount(1);
  const [own, plus] = [(await button.boundingBox())!, (await button.locator("svg").boundingBox())!];
  expect(own.width).toBe(own.height);
  expect(plus.x + plus.width / 2).toBeCloseTo(own.x + own.width / 2, 1);
  await button.click();
  const dialog = page.getByRole("dialog", { name: "Schlüssel erstellen" });
  await expect(dialog.getByRole("textbox", { name: "Name" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  await expect(button).toBeFocused();
});

for (const width of [320, 390, 768, 820, 1024, 1280, 1440])
  test(`the start page is whole and as tall before any of its code runs at ${width}px, and shows its tabs whole`, async ({ browser }) => {
    const seen = async (javaScriptEnabled: boolean, path: string) => {
      const context = await browser.newContext({ javaScriptEnabled, viewport: { width, height: 900 }, reducedMotion: "reduce" });
      const page = await context.newPage();
      if (javaScriptEnabled) await open(page, path);
      else await page.goto(path);
      const view = page.locator("main section").first();
      await expect(view.getByText("checkout-web")).toBeVisible();
      const line = view.locator("[role=group] svg path").first();
      expect((await line.boundingBox())!.width).toBeGreaterThan(150);
      const cut = await view.getByRole("tablist").evaluate((list) => list.scrollWidth - list.clientWidth);
      const height = (await view.boundingBox())!.height;
      await context.close();
      return { cut, height };
    };
    for (const path of ["/", "/de"]) {
      const [before, after] = [await seen(false, path), await seen(true, path)];
      expect(after.cut, path).toBeLessThanOrEqual(0);
      expect(Math.abs(after.height - before.height), path).toBeLessThanOrEqual(2);
    }
  });

test("a key opens with what it is, and can be disabled", async ({ page }) => {
  await open(page, "/");
  await scene(page).getByText("checkout-web").click();
  const dialog = page.getByRole("dialog", { name: "checkout-web" });
  await expect(dialog.getByText("8 min ago")).toBeVisible();
  await dialog.getByRole("button", { name: "Disable" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(scene(page).locator("[data-row]").first()).toContainText("Disabled");
});

test("what every page loads for the sidebar carries no component's page", () => {
  const files = readdirSync(`${showcase}dist/_astro`).filter((f) => /^(DocsSidebar|DocsSearch)\..*\.js$/.test(f));
  expect(files.length).toBeGreaterThan(0);
  for (const f of files) expect(statSync(`${showcase}dist/_astro/${f}`).size, f).toBeLessThan(60_000);
});

for (const [width, height] of [
  [390, 844],
  [820, 1180],
  [1440, 900],
  [1920, 1080],
] as const)
  test(`everything on the start page begins at one edge at ${width}px, and nothing runs out of it`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await open(page, "/");
    const left = (what: ReturnType<Page["locator"]>) => what.first().evaluate((el) => Math.round(el.getBoundingClientRect().left));
    const edge = await left(page.getByRole("heading", { level: 1 }));
    expect(await left(scene(page))).toBe(edge);
    expect(await left(page.getByRole("heading", { level: 2, name: "Icons" }))).toBe(edge);
    expect(await left(page.getByRole("heading", { level: 2, name: "Components" }))).toBe(edge);
    // The link's text, not the box around it, which reaches 6px past it.
    expect((await left(page.getByRole("region", { name: "Button", exact: true }).getByRole("link"))) + 6).toBe(edge);
    expect(await left(page.locator(".k-icon-row svg"))).toBe(edge);
    expect(await page.locator("#k-panel").evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
  });

test("the icons of the start page lead to their own, and the count is the page's", async ({ page }) => {
  await open(page, "/de");
  await expect(page.getByRole("link", { name: `Alle ${icons.length}` })).toHaveAttribute("href", "/de/icons");
  await expect(page.locator(".k-icon-row a")).toHaveCount(20);
  await page.locator(".k-icon-row a").first().click();
  await expect(page).toHaveURL(/\/de\/icons#key$/);
});

test("the search finds an icon by what it means and a heading by the text and the code under it", async ({ page }) => {
  await open(page, "/components/button");
  const find = async (words: string, name: RegExp) => {
    await page.keyboard.press("ControlOrMeta+k");
    const dialog = page.getByRole("dialog");
    await dialog.getByRole("combobox").fill(words);
    await dialog.getByRole("option", { name }).first().click();
    await expect(dialog).toHaveCount(0);
    await settle(page);
  };
  await find("trash", /^delete/);
  await expect(page).toHaveURL(/\/icons#delete$/);
  await find("suppressHydrationWarning", /^Providers/);
  await expect(page).toHaveURL(/\/installation#providers$/);
  await expect(page.getByRole("heading", { name: "Providers" })).toBeInViewport();
  await find("LinkProvider", /^Links/);
  await expect(page).toHaveURL(/\/installation#links$/);
});

test("the search leaves no page out and puts a page of that name before an icon", async ({ page }) => {
  await open(page, "/");
  await page.keyboard.press("ControlOrMeta+k");
  const dialog = page.getByRole("dialog");
  const options = dialog.getByRole("option");
  for (const [words, first] of [
    ["copy", /^CopyButton/],
    ["dark", /^Theming/],
    ["filter", /^Filter/],
  ] as const) {
    await dialog.getByRole("combobox").fill(words);
    await expect(options.first(), words).toHaveText(first);
  }
  await dialog.getByRole("combobox").fill("chart");
  for (const name of [/^Meter/, /^Dashboard/, /^Waterfall/]) await expect(options.filter({ hasText: name }).first()).toBeAttached();
});

test("every heading of a guide the search leads to stands on its page", () => {
  for (const lang of ["en", "de", "zh-CN"])
    for (const { path, id } of guideSections(showcase, lang)) {
      const html = readFileSync(`${showcase}dist${lang === "en" ? "" : `/${lang}`}${path}.html`, "utf8");
      expect(html.includes(`id="${id}"`), `${lang} ${path}#${id}`).toBe(true);
    }
});

test("a component's page and its foot stand on one edge, with its contents beside it", async ({ page }) => {
  for (const [width, slug] of [
    [1440, "segmented"],
    [1440, "switch"],
    [1920, "button"],
    [1024, "segmented"],
  ] as const) {
    await page.setViewportSize({ width, height: 900 });
    await open(page, `/components/${slug}`);
    const left = (el: ReturnType<Page["locator"]>) => el.evaluate((node) => Math.round(node.getBoundingClientRect().left));
    expect(await left(page.getByRole("heading", { level: 1 })), slug).toBe(await left(page.getByRole("navigation", { name: "Previous and next page" })));
    const contents = page.getByRole("navigation", { name: "On this page" });
    if (width < 1400) await expect(contents).toBeHidden();
    else {
      const [box, article] = [(await contents.boundingBox())!, (await page.locator("main article").boundingBox())!];
      expect(box.x - (article.x + article.width)).toBe(48);
    }
  }
});

test("a guide's headings lead to themselves, its contents to them, and its foot to the page before and after", async ({ page }) => {
  await open(page, "/installation");
  await page.locator("aside, main").getByRole("navigation", { name: "On this page" }).getByRole("link", { name: "Server components" }).click();
  await expect(page).toHaveURL(/#server-components$/);
  await page.getByRole("heading", { name: "Styles" }).getByRole("link").click();
  await expect(page).toHaveURL(/#styles$/);
  await expect(page.getByRole("heading", { name: "Styles" })).toBeInViewport();
  const steps = page.getByRole("navigation", { name: "Previous and next page" });
  await steps.getByRole("link", { name: /Theming/ }).click();
  await expect(page).toHaveURL(/\/theming$/);
  await expect(page.locator("#k-panel")).toHaveJSProperty("scrollTop", 0);
  await expect(steps.getByRole("link", { name: /Installation/ })).toBeVisible();
});

test("the install command follows the package manager, and code says when the browser refuses to copy it", async ({ page }) => {
  await page.addInitScript(() => {
    navigator.clipboard.writeText = () => Promise.reject(new Error("refused"));
    document.execCommand = () => false;
  });
  await open(page, "/installation");
  await page.getByRole("radiogroup", { name: "Package manager" }).getByRole("radio", { name: "pnpm" }).click();
  await expect(page.getByText("pnpm add @logicplanes/kaeso-ui react react-dom")).toBeVisible();
  await page.getByRole("main").getByRole("button", { name: "Copy code" }).first().click();
  await expect(page.getByText("The browser refused to copy.").first()).toBeVisible();
  expect(await page.evaluate(() => getSelection()?.toString())).toBe("pnpm add @logicplanes/kaeso-ui react react-dom");
  const code = page.locator("[data-code-view]").first();
  await code.hover();
  await code.getByRole("button", { name: "Copy code" }).click();
  await expect(code.getByText("The browser refused to copy.")).toBeVisible();
  expect(await page.evaluate(() => getSelection()?.toString())).toContain('@import "tailwindcss";');
});

test("under a finger the code's copy button is always there", async ({ browser }) => {
  const page = await (await browser.newContext({ hasTouch: true, isMobile: true, viewport: { width: 390, height: 844 } })).newPage();
  await open(page, "/theming");
  await expect(page.locator("[data-code-view]").getByRole("button", { name: "Copy code" }).first()).toHaveCSS("opacity", "1");
  await page.context().close();
});
