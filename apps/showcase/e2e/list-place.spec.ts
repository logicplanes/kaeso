import { expect, test, type Locator, type Page } from "@playwright/test";
import { hydrated, open, settle, travel } from "./support";

const list = (page: Page) => page.locator("[data-docs-list]:visible");
const row = (page: Page, name: string) => list(page).getByRole("link", { name, exact: true });
const top = (locator: Locator) => locator.evaluate((el) => Math.round(el.getBoundingClientRect().top));
const scrolled = (locator: Locator) => locator.evaluate((el) => el.scrollTop);
const scrollList = (page: Page, to: number) => list(page).evaluate((el, y) => el.scrollTo({ top: y, behavior: "instant" }), to);

/** Where a row and its list stand in every frame, each place noted once. */
async function follow(page: Page, name: string) {
  await page.evaluate((title) => {
    const seen: string[] = [];
    Object.assign(window, { places: seen });
    const look = () => {
      const lists = [...document.querySelectorAll<HTMLElement>("[data-docs-list]")].filter((el) => el.clientHeight);
      for (const el of lists) {
        const link = [...el.querySelectorAll("a")].find((a) => a.textContent === title);
        const place = `${link ? Math.round(link.getBoundingClientRect().top) : "gone"} at ${Math.round(el.scrollTop)}`;
        if (seen.at(-1) !== place) seen.push(place);
      }
      requestAnimationFrame(look);
    };
    look();
  }, name);
  return () => page.evaluate(() => (window as unknown as { places: string[] }).places);
}

async function holdCode(page: Page, code: string | RegExp = "**/*.js") {
  let go!: () => void;
  const held = new Promise<void>((resolve) => (go = resolve));
  await page.route(code, async (route) => {
    await held;
    await route.continue();
  });
  return async () => {
    go();
    await hydrated(page);
  };
}

async function expectInSight(page: Page, name: string) {
  await expect(row(page, name)).toHaveAttribute("aria-current", "page");
  const [box, own] = [(await list(page).boundingBox())!, (await row(page, name).boundingBox())!];
  expect(own.y, `${name} is under the list's upper edge`).toBeGreaterThanOrEqual(Math.floor(box.y));
  expect(own.y + own.height, `${name} is over the list's lower edge`).toBeLessThanOrEqual(Math.ceil(box.y + box.height));
}

async function expectInTheMiddle(page: Page, name: string) {
  await expectInSight(page, name);
  const [box, own] = [(await list(page).boundingBox())!, (await row(page, name).boundingBox())!];
  expect(Math.abs(own.y + own.height / 2 - (box.y + box.height / 2))).toBeLessThanOrEqual(2);
}

async function search(page: Page, name: string) {
  await page.getByRole("button", { name: "Search", exact: true }).first().click();
  await page.getByRole("combobox").fill(name);
  await page.getByRole("option", { name }).first().click();
}

for (const browser of ["this browser", "a browser that can't move the list whole and gives a pressed link no focus"]) {
  test(`a page chosen far down leaves the list where it is, in ${browser}`, async ({ page }) => {
    if (browser !== "this browser")
      await page.addInitScript(() => {
        delete (Element.prototype as { moveBefore?: unknown }).moveBefore;
        addEventListener("mousedown", (e) => (e.target as Element).closest("a") && e.preventDefault());
      });
    await open(page, "/components/button");
    await scrollList(page, 2000);
    for (const name of ["Status", "Meter", "Toast"]) {
      const wanted = row(page, name);
      await wanted.scrollIntoViewIfNeeded();
      const seen = await follow(page, name);
      const before = `${await top(wanted)} at ${Math.round(await scrolled(list(page)))}`;
      await wanted.click();
      await expect(page).toHaveURL(new RegExp(`/${name.toLowerCase()}$`));
      await expect(wanted).toHaveAttribute("aria-current", "page");
      await settle(page);
      expect(await seen()).toEqual([before]);
      expect(await scrolled(page.locator("#k-panel"))).toBe(0);
    }
  });
}

test("a row cut by the list's edge stays cut when it is pressed", async ({ page }) => {
  await open(page, "/components/button");
  const y = await row(page, "Status").evaluate((el) => {
    const scroller = el.closest("[data-docs-list]")!;
    scroller.scrollTop += el.getBoundingClientRect().top - scroller.getBoundingClientRect().top + 12;
    return Math.round(scroller.scrollTop);
  });
  const seen = await follow(page, "Status");
  const box = (await row(page, "Status").boundingBox())!;
  await page.mouse.click(box.x + 40, box.y + box.height - 6);
  await expect(page).toHaveURL(/\/status$/);
  await settle(page);
  expect(await seen()).toEqual([`${Math.round(box.y)} at ${y}`]);
});

test("a row pressed with the keyboard keeps the focus and its place", async ({ page }) => {
  await open(page, "/components/button");
  await row(page, "Status").focus();
  await settle(page);
  const seen = await follow(page, "Status");
  const before = await seen();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/status$/);
  await settle(page);
  await expect(row(page, "Status")).toBeFocused();
  expect(await seen()).toEqual(before);
});

test("a page opened by its address stands in the middle of the list before any code has run", async ({ page }) => {
  const go = await holdCode(page);
  await page.goto("/components/status", { waitUntil: "commit" });
  await expect(row(page, "Status")).toBeVisible();
  await expectInTheMiddle(page, "Status");
  const seen = await follow(page, "Status");
  await go();
  await settle(page);
  expect(await seen()).toHaveLength(1);

  // Left somewhat higher, but in sight, a reload changes nothing.
  await list(page).evaluate((el) => el.scrollBy({ top: 120, behavior: "instant" }));
  const place = await scrolled(list(page));
  await settle(page);
  await page.reload();
  await settle(page);
  expect(await scrolled(list(page))).toBe(place);
  await scrollList(page, 0);
  await settle(page);
  await page.reload();
  await settle(page);
  await expectInTheMiddle(page, "Status");
});

test("a page come to by a link, the search, back and forward is in sight, and the list moves only for that", async ({ page }) => {
  await open(page, "/components/button");
  await search(page, "Toast");
  await expect(page).toHaveURL(/\/toast$/);
  await settle(page);
  await expectInTheMiddle(page, "Toast");
  await travel(page, "goBack", "Button");
  await expectInSight(page, "Button");
  await travel(page, "goForward", "Toast");
  await expectInSight(page, "Toast");

  const place = await scrolled(list(page));
  await page.locator("#k-panel").evaluate((panel) => {
    const link = Object.assign(document.createElement("a"), { href: "/components/banner", textContent: "To Banner" });
    panel.prepend(link);
  });
  await page.getByRole("link", { name: "To Banner" }).click();
  await expect(page).toHaveURL(/\/banner$/);
  await settle(page);
  await expectInSight(page, "Banner");
  expect(await scrolled(list(page))).toBe(place);
});

test("a group somebody closed stays closed, and opens for a page come to from elsewhere", async ({ page }) => {
  await open(page, "/components/toast");
  const heading = list(page).getByRole("button", { name: "Buttons and links" });
  await heading.click();
  await expect(heading).toHaveAttribute("aria-expanded", "false");
  await expect(row(page, "Button")).toHaveCount(0);
  await row(page, "Banner").click();
  await expect(page).toHaveURL(/\/banner$/);
  await settle(page);
  await expect(heading).toHaveAttribute("aria-expanded", "false");
  // Closed from the first frame, so nothing over the page's row goes when the site's code comes.
  const go = await holdCode(page);
  await page.reload({ waitUntil: "commit" });
  await expect(row(page, "Banner")).toBeVisible();
  await expect(heading).toHaveAttribute("aria-expanded", "false");
  await expect(row(page, "Button")).toBeHidden();
  const stands = await follow(page, "Banner");
  await go();
  await settle(page);
  // The row doesn't move, whatever the sidebar takes away over it.
  expect(new Set((await stands()).map((place) => place.split(" at ")[0])).size).toBe(1);
  await expect(heading).toHaveAttribute("aria-expanded", "false");
  await expect(row(page, "Button")).toHaveCount(0);
  await expectInSight(page, "Banner");

  await search(page, "Button");
  await expect(page).toHaveURL(/\/button$/);
  await settle(page);
  await expect(heading).toHaveAttribute("aria-expanded", "true");
  await expectInSight(page, "Button");

  // Closing it on the way out would pull the pressed row up.
  await row(page, "Meter").scrollIntoViewIfNeeded();
  const seen = await follow(page, "Meter");
  const before = await seen();
  await row(page, "Meter").click();
  await expect(page).toHaveURL(/\/meter$/);
  await settle(page);
  expect(await seen()).toEqual(before);
  await page.reload();
  await settle(page);
  await expect(heading).toHaveAttribute("aria-expanded", "false");
});

test("another language leaves the list where it is", async ({ page }) => {
  await open(page, "/components/toast");
  await list(page).evaluate((el) => el.scrollBy({ top: -90, behavior: "instant" }));
  const seen = await follow(page, "Toast");
  const before = await seen();
  await page.getByRole("button", { name: "Language: English" }).first().click();
  await page.getByRole("menuitemradio", { name: "Deutsch" }).click();
  await expect(page).toHaveURL(/\/de\/components\/toast$/);
  await settle(page);
  await expect(row(page, "Toast")).toHaveAttribute("href", "/de/components/toast");
  await expect(row(page, "Toast")).toHaveAttribute("aria-current", "page");
  expect(await seen()).toEqual(before);
});

test("a page starts at its top, and going back leads to where one had been reading", async ({ page }) => {
  const panel = page.locator("#k-panel");
  await open(page, "/theming");
  await panel.evaluate((el) => el.scrollTo({ top: 640, behavior: "instant" }));
  await settle(page);
  await row(page, "Button").click();
  await expect(page).toHaveURL(/\/button$/);
  await settle(page);
  expect(await scrolled(panel)).toBe(0);
  await panel.evaluate((el) => el.scrollTo({ top: 300, behavior: "instant" }));
  await settle(page);
  await travel(page, "goBack", "Theming");
  expect(await scrolled(panel)).toBe(640);
  await travel(page, "goForward", "Button");
  expect(await scrolled(panel)).toBe(300);
  await page.reload();
  await settle(page);
  expect(await scrolled(panel)).toBe(300);
});

test("what is read up to the moment the next page stands there counts, also when the browser hasn't told of the scrolling yet", async ({ page }) => {
  const panel = page.locator("#k-panel");
  /** Scrolls the page in the very moment before another takes its place: the browser tells of it with its next frame, too late. */
  const scrollAtTheEnd = (top: number) =>
    page.evaluate(
      (to) =>
        document.addEventListener("astro:after-preparation", () => document.getElementById("k-panel")?.scrollTo({ top: to, behavior: "instant" }), {
          once: true,
        }),
      top,
    );
  await open(page, "/theming");
  await scrollAtTheEnd(640);
  await row(page, "Button").click();
  await expect(page).toHaveURL(/\/button$/);
  await settle(page);
  expect(await scrolled(panel)).toBe(0);
  await scrollAtTheEnd(300);
  await travel(page, "goBack", "Theming");
  expect(await scrolled(panel)).toBe(640);
  await travel(page, "goForward", "Button");
  expect(await scrolled(panel)).toBe(300);
});

test("a page opened after going back starts at its top, and stays there on the way back", async ({ page }) => {
  const panel = page.locator("#k-panel");
  const to = async (name: string) => {
    await row(page, name).click();
    await expect(row(page, name)).toHaveAttribute("aria-current", "page");
    await settle(page);
  };
  await open(page, "/theming");
  await to("Button");
  await panel.evaluate((el) => el.scrollTo({ top: 300, behavior: "instant" }));
  await settle(page);
  await travel(page, "goBack", "Theming");
  await to("CopyButton");
  await to("Link");
  await travel(page, "goBack", "CopyButton");
  expect(await scrolled(panel)).toBe(0);
});

test("going back from a heading of the page leads to where one had been reading", async ({ page }) => {
  const panel = page.locator("#k-panel");
  await open(page, "/theming");
  const headings = page.getByRole("navigation", { name: "On this page" }).filter({ visible: true }).getByRole("link");
  await headings.nth(2).click();
  await expect.poll(() => scrolled(panel)).toBeGreaterThan(0);
  await settle(page);
  await page.goBack();
  await expect.poll(() => scrolled(panel)).toBe(0);
  await headings.nth(1).click();
  await expect.poll(() => scrolled(panel)).toBeGreaterThan(0);
  await settle(page);
  await panel.evaluate((el) => el.scrollBy({ top: -80, behavior: "instant" }));
  await settle(page);
  const there = await scrolled(panel);
  await page.goBack();
  await expect.poll(() => scrolled(panel)).toBe(0);
  await page.goForward();
  await expect.poll(() => scrolled(panel)).toBe(there);
});

test("a row pressed before the sidebar's code has come opens its page with the list where it was", async ({ page }) => {
  const go = await holdCode(page, /DocsSidebar[^/]*\.js/);
  // Not until "load": Safari's waits for the code held back here.
  await page.goto("/components/button", { waitUntil: "domcontentloaded" });
  await scrollList(page, 2000);
  const wanted = row(page, "Status");
  await wanted.scrollIntoViewIfNeeded();
  const before = await top(wanted);
  await wanted.click();
  await expect(page).toHaveURL(/\/status$/);
  await go();
  await settle(page);
  await expect(wanted).toHaveAttribute("aria-current", "page");
  expect(await top(wanted)).toBe(before);
});

test.describe("in a small window", () => {
  test.use({ viewport: { width: 390, height: 844 } });

  test("the sheet opens where it was left, with the current page in sight", async ({ page }) => {
    await open(page, "/components/toast");
    const navigation = page.getByRole("button", { name: "Open navigation" }).first();
    await navigation.click();
    await expectInTheMiddle(page, "Toast");
    await list(page).evaluate((el) => el.scrollBy({ top: 200, behavior: "instant" }));
    const place = await scrolled(list(page));
    const seen = await follow(page, "Banner");
    const before = await seen();
    await row(page, "Banner").click();
    await expect(page).toHaveURL(/\/banner$/);
    await expect(list(page)).toHaveCount(0);
    await settle(page);
    expect(await seen()).toEqual(before);
    await navigation.click();
    await expectInSight(page, "Banner");
    expect(await scrolled(list(page))).toBe(place);
  });
});
