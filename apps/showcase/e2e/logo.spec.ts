import { expect, test } from "@playwright/test";

test.use({ viewport: { width: 390, height: 844 }, javaScriptEnabled: false });

test("the phone header draws the full wordmark before scripts load", async ({ page }) => {
  await page.goto("/components/logo");
  const home = page.locator("header").getByRole("link", { name: "Kaeso UI home", exact: true });
  await expect(home).toBeInViewport({ ratio: 1 });
  await expect(home.locator("svg path")).toHaveCount(5);
});

test("the mark and wordmark fit together in the first theme on a phone", async ({ page }) => {
  await page.goto("/components/logo/states");
  const wordmark = page.locator('[data-states-theme="light"] [data-matrix="Mark and wordmark"] svg').last();
  await expect(wordmark).toBeInViewport({ ratio: 1 });
});
