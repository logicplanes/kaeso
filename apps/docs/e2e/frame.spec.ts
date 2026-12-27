import type { Locator, Page } from "@playwright/test";
import { expect, test } from "./support";

const PAGE = "/guides/keys-and-limits";
const body = (page: Page) => page.locator("[data-frame-body]");
async function box(of: Locator) {
  const found = await of.boundingBox();
  if (!found) throw new Error("nothing is drawn there");
  return found;
}
const scrolled = (page: Page) => body(page).evaluate((el) => el.scrollTop);

// React may take the page over a moment after its markup is there.
const scrollsWith = (page: Page, key: string) =>
  expect(async () => {
    await page.keyboard.press(key);
    await expect.poll(() => scrolled(page), { timeout: 500 }).toBeGreaterThan(20);
  }).toPass();

test.describe("the keys that scroll", () => {
  test.use({ viewport: { width: 1440, height: 500 } });

  for (const key of ["Space", "PageDown", "ArrowDown", "End"]) {
    test(`${key} scrolls a page just opened`, async ({ page }) => {
      await page.goto(PAGE);
      await scrollsWith(page, key);
      await expect(body(page)).toHaveCSS("outline-style", "none");
    });
  }

  test("Page Down scrolls the page after Skip to content, and after a click in the navigation", async ({ page }) => {
    await page.goto(PAGE);
    await page.keyboard.press("Tab");
    await page.keyboard.press("Enter");
    await expect(page.getByRole("main")).toBeFocused();
    await scrollsWith(page, "PageDown");

    await page.getByRole("navigation", { name: "Documentation" }).getByRole("link", { name: "Provider keys" }).click();
    await expect(page.getByRole("heading", { level: 1, name: "Provider keys" })).toBeVisible();
    await expect.poll(() => scrolled(page)).toBe(0);
    await page.keyboard.press("PageDown");
    await expect.poll(() => scrolled(page)).toBeGreaterThan(20);
  });
});

test("the button that brings the navigation back stays while the page scrolls", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 500 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto(PAGE);
  await page.getByRole("button", { name: "Collapse sidebar" }).click();
  const expand = page.getByRole("button", { name: "Expand sidebar" });
  const [at, title] = [await box(expand), await box(page.getByRole("heading", { level: 1 }))];
  await body(page).evaluate((el) => (el.scrollTop = 400));
  expect(await expand.boundingBox()).toMatchObject({ x: at.x, y: at.y });
  expect(at.x + at.width, "it stands beside the text, not over it").toBeLessThan(title.x);
  await expand.click();
  await expect(page.getByRole("navigation", { name: "Documentation" })).toBeVisible();
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test("the navigation opens with its first line on the bar's, wide enough for a finger, and a cross closes it", async ({ page }) => {
    await page.goto(PAGE);
    const home = page.getByRole("banner").getByRole("link", { name: "Kaeso documentation home" });
    const [bar, title] = [await box(home), await box(page.getByRole("heading", { level: 1 }))];
    expect(title.x, "the page's text stands on the gutter of the bar").toBe(16);
    await page.getByRole("button", { name: "Open navigation" }).tap();
    const sheet = page.getByRole("dialog", { name: "Navigation" });
    await expect.poll(() => sheet.boundingBox()).toMatchObject({ x: 0, width: 320 });
    expect(await sheet.getByRole("link", { name: "Kaeso documentation home" }).boundingBox()).toEqual(bar);
    await sheet.getByRole("button", { name: "Close navigation" }).tap();
    await expect(sheet).toBeHidden();
  });
});

test("on paper the page stands alone, in full", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 500 });
  await page.goto(PAGE);
  await page.emulateMedia({ media: "print" });
  await expect(page.locator("[data-sidebar-root]")).toBeHidden();
  const { inside, foot } = await body(page).evaluate((el) => ({
    inside: el.getBoundingClientRect().bottom,
    foot: el.querySelector("footer")?.getBoundingClientRect().bottom ?? 0,
  }));
  expect(foot, "the page is longer than the window").toBeGreaterThan(500);
  expect(inside).toBeGreaterThanOrEqual(foot);
  expect(await page.evaluate(() => document.documentElement.scrollHeight)).toBeGreaterThanOrEqual(Math.floor(inside));
});

test("the page's panel has an edge with forced colors", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  await page.goto(PAGE);
  await expect(page.getByRole("main")).toHaveCSS("outline-style", "solid");
});
