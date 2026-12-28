import { expect, test } from "@playwright/test";
import { open } from "./support";

test("the tabs of a page's header can be reached and moved through by keyboard", async ({ page }) => {
  await open(page, "/components/tabs/examples");
  const list = page.getByRole("tablist", { name: "Models" }).first();
  await expect(list.locator('[role="tab"][tabindex="0"]')).toHaveCount(1);
  await list.getByRole("tab", { name: "Catalogue" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(list.getByRole("tab", { name: "Aliases" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(list.getByRole("tab", { name: "Aliases" })).toHaveAttribute("aria-selected", "true");
});

test("underlined tabs stand on their column's edges, and nothing cuts the first one's focus ring", async ({ page }) => {
  await open(page, "/components/tabs/states");
  const list = page.locator('[data-states-theme="light"] [role=tablist]').filter({ hasText: "Antwortzeiten" });
  const at = await list.evaluate((el) => {
    const column = el.parentElement!.getBoundingClientRect();
    const label = el.querySelector("[role=tab] > span")!;
    const { outlineOffset } = getComputedStyle(label);
    const { left } = label.getBoundingClientRect();
    return { label: left - column.left, room: left - el.getBoundingClientRect().left, ring: parseFloat(outlineOffset) + 2 };
  });
  expect(at.label).toBe(0);
  expect(at.room).toBeGreaterThanOrEqual(at.ring);
});

test("a row that is cut scrolls until the chosen tab is clear of the fade", async ({ page }) => {
  await open(page, "/components/tabs");
  const list = page.getByRole("tablist", { name: "Analytics" }).first();
  await list.scrollIntoViewIfNeeded();
  await list.evaluate((el) => (el.style.width = "200px"));
  await list.getByRole("tab", { name: "Models" }).click();
  await expect
    .poll(() =>
      list.evaluate((el) => {
        const row = el.getBoundingClientRect();
        const tab = el.querySelector('[aria-selected="true"]')!.getBoundingClientRect();
        return Math.min(tab.left - row.left, row.right - tab.right);
      }),
    )
    .toBeGreaterThanOrEqual(32);
});

test.describe("under a finger", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  test("underlined tabs are 44px high", async ({ page }) => {
    await open(page, "/components/tabs");
    const heights = await page
      .getByRole("tablist", { name: "Request" })
      .first()
      .getByRole("tab")
      .evaluateAll((els) => els.map((el) => el.getBoundingClientRect().height));
    expect(heights).toEqual([44, 44, 44]);
  });
});
