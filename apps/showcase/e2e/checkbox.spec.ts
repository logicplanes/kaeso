import { expect, test } from "@playwright/test";
import { open } from "./support";

test("a box ticked by keyboard shows its check at once, one that is pressed draws it", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await open(page, "/components/checkbox");
  const box = page.getByRole("checkbox", { name: "Platform API" }).first();
  const draw = () => box.locator(".check-draw").evaluate((check) => parseFloat(getComputedStyle(check).transitionDuration));
  await box.focus();
  await page.keyboard.press("Space");
  await expect(box).toBeChecked();
  expect(await draw()).toBe(0);
  await page.getByText("Platform API", { exact: true }).first().dblclick();
  await expect(box).toBeChecked();
  expect(await draw()).toBeGreaterThan(0);
  expect(await page.evaluate(() => getSelection()?.toString().trim())).toBe("");
});

test("why a lone box is wrong stands close under its words, on their edge", async ({ page }) => {
  await open(page, "/components/checkbox/states");
  const words = (text: string) =>
    page
      .getByText(text, { exact: true })
      .first()
      .evaluate((element) => {
        const range = document.createRange();
        range.selectNodeContents(element);
        const { x, top, bottom } = range.getBoundingClientRect();
        return { x, top, bottom };
      });
  const label = await words("I accept the data processing terms");
  const error = await words("Accept the data processing terms to create the organization.");
  expect(error.x).toBeCloseTo(label.x, 0);
  expect(error.top - label.bottom).toBeLessThan(12);
});

test.describe("Checkbox under a finger", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  test("gives every box 44px", async ({ page }) => {
    await open(page, "/components/checkbox");
    const heights = await page.locator("[data-choice-row]").evaluateAll((rows) => rows.map((row) => row.getBoundingClientRect().height));
    expect(heights.length).toBeGreaterThan(10);
    expect(Math.min(...heights)).toBeGreaterThanOrEqual(44);
  });
});
