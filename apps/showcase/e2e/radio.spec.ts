import { expect, test } from "@playwright/test";
import { open } from "./support";

test("two quick presses on a choice mark none of its words", async ({ page }) => {
  await open(page, "/components/radio");
  const words = page.getByText("Metadata, one request per line.").first();
  await words.dblclick();
  await expect(page.getByRole("radio", { name: "JSON Lines", exact: true }).first()).toBeChecked();
  expect(await page.evaluate(() => getSelection()?.toString().trim())).toBe("");
});

test("a press on the field's label leads to the chosen option, and the arrow keys pass over one that is off", async ({ page }) => {
  await open(page, "/components/radio");
  await page.getByText("Who sets its members", { exact: true }).click();
  await expect(page.getByRole("radio", { name: "Sign-ins" })).toBeFocused();
  const off = page.getByRole("radiogroup", { name: "Format" }).filter({ has: page.getByRole("radio", { name: "With content", exact: true }) });
  await off.getByRole("radio", { name: "JSON Lines" }).focus();
  await page.keyboard.press("ArrowDown");
  await expect(off.getByRole("radio", { name: "JSON Lines" })).toBeFocused();
  await expect(off.getByRole("radio", { name: "With content" })).not.toBeChecked();
});

test.describe("Radio under a finger", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  test("gives every choice 44px", async ({ page }) => {
    await open(page, "/components/radio");
    const heights = await page.locator("[data-choice-row]").evaluateAll((rows) => rows.map((row) => row.getBoundingClientRect().height));
    expect(heights.length).toBeGreaterThan(10);
    expect(Math.min(...heights)).toBeGreaterThanOrEqual(44);
  });
});
