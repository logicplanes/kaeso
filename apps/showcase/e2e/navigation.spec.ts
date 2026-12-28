import { expect, test } from "@playwright/test";
import { open } from "./support";

test.describe("with a coarse pointer", () => {
  test.use({ hasTouch: true, isMobile: true, viewport: { width: 390, height: 844 } });
  test("navigation rows grow to 36px", async ({ page }) => {
    await open(page, "/components/sidebar/states");
    const heights = await page
      .locator('[data-states-theme="light"] [data-sidebar-root] li > a, [data-states-theme="light"] [data-sidebar-root] li > button')
      .evaluateAll((els) => els.slice(0, 6).map((el) => Math.round(el.getBoundingClientRect().height)));
    expect(heights.length).toBeGreaterThan(0);
    for (const h of heights) expect(h).toBe(36);
  });
});
