import type { Locator, Page } from "@playwright/test";
import { atRest } from "../../../packages/ui/test/stands";
import { expect, test } from "./support";

// Low enough that the few pages of the fixture need scrolling.
test.use({ viewport: { width: 1440, height: 360 } });

const list = (page: Page) => page.locator("[data-docs-list]:visible");
const row = (page: Page, name: string) => list(page).getByRole("link", { name, exact: true });
const heading = (page: Page, name: string) => list(page).getByRole("button", { name });
const body = (page: Page) => page.locator("[data-frame-body]");
async function boxOf(locator: Locator) {
  const box = await locator.boundingBox();
  if (!box) throw new Error("it is not on the page");
  return box;
}
const top = async (page: Page, name: string) => Math.round((await boxOf(row(page, name))).y);
const scrolled = (page: Page) => list(page).evaluate((el) => el.scrollTop);

/** Where a row stands in every frame, each place noted once. */
async function follow(page: Page, name: string) {
  await page.evaluate((title) => {
    const seen: number[] = [];
    Object.assign(window, { places: seen });
    const look = () => {
      for (const link of document.querySelectorAll("[data-docs-list] a")) {
        if (link.textContent !== title || !link.clientHeight) continue;
        const place = Math.round(link.getBoundingClientRect().top);
        if (seen.at(-1) !== place) seen.push(place);
      }
      requestAnimationFrame(look);
    };
    look();
  }, name);
  return () => page.evaluate(() => (window as unknown as { places: number[] }).places);
}

const twoFrames = (page: Page) => page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))));

async function expectInSight(page: Page, name: string) {
  await expect(row(page, name)).toHaveAttribute("aria-current", "page");
  const [box, own] = await Promise.all([boxOf(list(page)), boxOf(row(page, name))]);
  expect(own.y).toBeGreaterThanOrEqual(Math.floor(box.y));
  expect(own.y + own.height).toBeLessThanOrEqual(Math.ceil(box.y + box.height));
}

test("a row pressed under the group one leaves stays where it is, with the focus", async ({ page }) => {
  await page.goto("/guides/keys-and-limits");
  await heading(page, "Reference").click();
  await atRest(page);
  await row(page, "Models").focus();
  await twoFrames(page);
  const before = await top(page, "Models");
  const seen = await follow(page, "Models");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL("/reference/models");
  await expect(page.getByRole("heading", { level: 1, name: "Models" })).toBeVisible();
  await expect(row(page, "Models")).toBeFocused();
  await atRest(page);
  expect(await seen()).toEqual([before]);
  expect(await body(page).evaluate((el) => el.scrollTop)).toBe(0);
});

test("a row cut by the list's edge stays cut when it is pressed", async ({ page }) => {
  await page.goto("/guides/keys-and-limits");
  await heading(page, "Reference").click();
  await atRest(page);
  await list(page).evaluate((el) => {
    const link = [...el.querySelectorAll("a")].find((a) => a.textContent === "Provider keys");
    el.scrollTop += (link?.getBoundingClientRect().top ?? 0) - el.getBoundingClientRect().top + 12;
  });
  await twoFrames(page);
  const seen = await follow(page, "Provider keys");
  const box = await boxOf(row(page, "Provider keys"));
  await page.mouse.click(box.x + 40, box.y + box.height - 6);
  await expect(page).toHaveURL("/guides/provider-keys");
  await expect(page.getByRole("heading", { level: 1, name: "Provider keys" })).toBeVisible();
  await atRest(page);
  expect(await seen()).toEqual([Math.round(box.y)]);
});

test("the page one opens is in sight from the first frame, and stays there when React brings the groups somebody opened", async ({ page }) => {
  await page.goto("/reference/platform-api/keys");
  await expectInSight(page, "Keys");
  await heading(page, "Guides").click();
  await expect(heading(page, "Guides")).toHaveAttribute("aria-expanded", "true");
  await atRest(page);
  await list(page).evaluate((el) => el.scrollTo({ top: 0, behavior: "instant" }));
  await twoFrames(page);

  let go!: () => void;
  const held = new Promise<void>((resolve) => (go = resolve));
  await page.route("**/assets/*.js", async (route) => {
    await held;
    await route.continue();
  });
  await page.reload({ waitUntil: "commit" });
  await expect(row(page, "Keys")).toBeVisible();
  await expect(() => expectInSight(page, "Keys")).toPass();
  await expect(heading(page, "Guides")).toHaveAttribute("aria-expanded", "false");
  const seen = await follow(page, "Keys");
  go();
  await expect(heading(page, "Guides")).toHaveAttribute("aria-expanded", "true");
  await atRest(page);
  expect(await seen()).toHaveLength(1);
});

test("another language leaves the list where it is", async ({ page }) => {
  await page.goto("/reference/models");
  await heading(page, "Guides").click();
  await atRest(page);
  await list(page).evaluate((el) => el.scrollTo({ top: 60, behavior: "instant" }));
  await twoFrames(page);
  const place = await scrolled(page);
  expect(place).toBeGreaterThan(0);
  await page.getByRole("button", { name: "Language: English" }).click();
  await page.getByRole("menuitemradio", { name: "Deutsch" }).click();
  await expect(page).toHaveURL("/de/reference/models");
  await expect(page.locator("html")).toHaveAttribute("lang", "de");
  expect(await scrolled(page)).toBe(place);
});

test("going back leads to where one had been reading, and a new page starts at its top", async ({ page }) => {
  await page.goto("/guides/keys-and-limits");
  await body(page).evaluate((el) => el.scrollTo({ top: 500, behavior: "instant" }));
  await twoFrames(page);
  await row(page, "Provider keys").click();
  await expect(page.getByRole("heading", { level: 1, name: "Provider keys" })).toBeVisible();
  expect(await body(page).evaluate((el) => el.scrollTop)).toBe(0);
  await page.goBack();
  await expect(page.getByRole("heading", { level: 1, name: "Keys and limits" })).toBeVisible();
  await expect.poll(() => body(page).evaluate((el) => el.scrollTop)).toBe(500);
  await expectInSight(page, "Keys and limits");
  await page.reload();
  expect(await body(page).evaluate((el) => el.scrollTop)).toBe(500);
});

test("going back from a heading, and to a page opened at one, leads to where one had been reading too", async ({ page }) => {
  const read = () => body(page).evaluate((el) => Math.round(el.scrollTop));
  await page.goto("/guides/keys-and-limits#checklist");
  await expect(page.getByRole("heading", { level: 2, name: "Checklist" })).toBeInViewport();
  await body(page).evaluate((el) => el.scrollTo({ top: 200, behavior: "instant" }));
  await twoFrames(page);
  await row(page, "Provider keys").click();
  await expect(page.getByRole("heading", { level: 1, name: "Provider keys" })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole("heading", { level: 1, name: "Keys and limits" })).toBeVisible();
  await expect.poll(read).toBe(200);
  await page.reload();
  await expect.poll(read).toBe(200);

  await page.getByRole("navigation", { name: "On this page" }).getByRole("link", { name: "Budgets" }).click();
  await expect(page).toHaveURL(/#budgets$/);
  await expect.poll(read).toBeGreaterThan(200);
  await twoFrames(page);
  const heading = await read();
  await body(page).evaluate((el) => el.scrollBy({ top: 150, behavior: "instant" }));
  await twoFrames(page);
  await page.goBack();
  await expect.poll(read).toBe(200);
  await page.goForward();
  await expect.poll(read).toBe(heading + 150);
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 420 }, hasTouch: true, isMobile: true });

  test("the sheet opens where it was left, with the current page in sight", async ({ page }) => {
    await page.goto("/reference/platform-api/keys");
    await page.getByRole("button", { name: "Open navigation" }).tap();
    await expectInSight(page, "Keys");
    await row(page, "Models").scrollIntoViewIfNeeded();
    await twoFrames(page);
    const place = await scrolled(page);
    await row(page, "Models").tap();
    await expect(page).toHaveURL("/reference/models");
    await expect(list(page)).toHaveCount(0);
    await page.getByRole("button", { name: "Open navigation" }).tap();
    await expectInSight(page, "Models");
    expect(await scrolled(page)).toBe(place);
  });
});
