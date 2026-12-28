import { expect, test, type Locator, type Page } from "@playwright/test";
import { open } from "./support";

const site = (page: Page) => page.getByRole("navigation", { name: "Documentation" }).first();
const demo = async (page: Page) => {
  await open(page, "/components/sidebar");
  return page.getByRole("navigation", { name: "Documentation" }).nth(1);
};
const at = (row: Locator) => row.evaluate((el) => el.getBoundingClientRect().toJSON() as DOMRect);

test("the page one is on stands in the sidebar's view, opened by its address or by a link on the page", async ({ page }) => {
  await open(page, "/components/sidebar");
  const current = site(page).locator('[aria-current="page"]');
  await expect(current).toHaveText("Sidebar");
  await expect(current).toBeInViewport({ ratio: 1 });
  await page.locator("main").getByRole("link", { name: "Tabs", exact: true }).click();
  await expect(current).toHaveText("Tabs");
  await expect(current).toBeInViewport({ ratio: 1 });
});

test("closed groups stand as one list, and a heading stays where it is when it is pressed", async ({ page }) => {
  const nav = await demo(page);
  const concepts = nav.getByRole("button", { name: "Concepts" });
  const operations = nav.getByRole("button", { name: "Operations" });
  const [first, second] = [await at(concepts), await at(operations)];
  expect(second.y - first.y - first.height).toBe(2);
  await concepts.click();
  await expect(nav.getByRole("link", { name: "Request flow" })).toBeVisible();
  expect((await at(concepts)).y).toBe(first.y);
  const last = await at(nav.getByRole("link", { name: "How limits work" }));
  expect((await at(operations)).y - last.y - last.height).toBe(20);
});

test("the headings, the names under them and the wordmark begin on one line", async ({ page }) => {
  const nav = await demo(page);
  const starts = await nav.evaluate((el) =>
    [...el.querySelectorAll("li a, button[aria-expanded] > span")].map((row) => {
      const text = document.createRange();
      text.selectNodeContents(row);
      return Math.round(text.getBoundingClientRect().x);
    }),
  );
  const mark = await at(nav.locator("svg").first());
  expect(starts.length).toBeGreaterThan(5);
  expect([...new Set(starts)]).toEqual([Math.round(mark.x)]);
});

test("the filter leaves the pages that match, with their groups open", async ({ page }) => {
  const nav = await demo(page);
  await nav.getByRole("searchbox", { name: "Filter pages" }).fill("back");
  await expect(nav.getByRole("link")).toHaveText(["Backups"]);
  await nav.getByRole("searchbox", { name: "Filter pages" }).fill("nothing like this");
  await expect(nav.getByText("No pages match")).toBeVisible();
});

test("with forced colours the current page is readable, and looks different from the focused one", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  const nav = await demo(page);
  const look = (row: Locator) =>
    row.evaluate((el) => {
      const { color, backgroundColor, outlineWidth } = getComputedStyle(el);
      return { color, backgroundColor, outlineWidth };
    });
  const current = nav.locator('[aria-current="page"]');
  const rest = await look(current);
  expect(rest.color).not.toBe(rest.backgroundColor);
  expect(rest.outlineWidth).toBe("1px");
  await nav.getByRole("searchbox", { name: "Filter pages" }).focus();
  for (let i = 0; i < 5; i++) await page.keyboard.press("Tab");
  await expect(current).toBeFocused();
  expect((await look(current)).outlineWidth).toBe("2px");
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test("an open heading keeps its arrow, since no pointer rests on it to bring it", async ({ page }) => {
    await open(page, "/components/sidebar/states");
    const heading = page.locator('[data-states-theme="light"]').getByRole("button", { name: "Concepts" });
    await expect(heading).toHaveAttribute("aria-expanded", "true");
    await expect(heading.locator("svg")).toHaveCSS("opacity", "1");
  });
});
