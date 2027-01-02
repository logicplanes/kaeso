import { expect, test } from "@playwright/test";

test.use({ viewport: { width: 390, height: 844 }, javaScriptEnabled: false });

test("the mark and wordmark fit together in the first theme on a phone", async ({ page }) => {
  await page.goto("/components/logo/states");
  const wordmark = page.locator('[data-states-theme="light"] [data-matrix="Mark and wordmark"] svg').last();
  await expect(wordmark).toBeInViewport({ ratio: 1 });
});
