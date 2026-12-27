import { expect, test } from "@playwright/test";
import { open } from "./support";

test("a select in a settings row ends its list on the row's edge, and keeps the focus and what was chosen while it is saved", async ({ page }) => {
  await open(page, "/components/select");
  const alerts = page.getByRole("combobox", { name: "Budget alerts" });
  await alerts.focus();
  await page.keyboard.press("Enter");
  const list = page.locator("[data-select-popup]");
  await expect(list.getByRole("option", { name: "Now" })).toBeFocused();
  expect(await list.evaluate((el) => el.closest("[data-align]")?.getAttribute("data-align"))).toBe("end");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(alerts).toHaveAttribute("aria-busy", "true");
  await expect(alerts).toBeFocused();
  await expect(alerts).toHaveText("Daily");
  await expect(alerts.locator(".k-spinner")).toBeVisible();
  await expect(alerts).not.toHaveAttribute("aria-busy");
  await expect(alerts).toBeFocused();
});

test("a press on a read-only select's value takes the value whole, to copy, and opens nothing", async ({ page }) => {
  await open(page, "/components/select");
  const field = page.locator("[role=combobox][aria-readonly=true]:not([aria-busy], [aria-disabled])").first();
  await field.getByText("30 days").click();
  await expect(page.getByRole("listbox")).toHaveCount(0);
  expect(await page.evaluate(() => getSelection()?.toString())).toBe("30 days");
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  test("a select's value is as large as a text field's", async ({ page }) => {
    await open(page, "/components/select");
    const size = (await page
      .getByRole("combobox")
      .first()
      .evaluate((el) => getComputedStyle(el).fontSize)) as string;
    expect(size).toBe("16px");
  });
});
