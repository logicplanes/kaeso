import { expect, test, type Page } from "@playwright/test";
import { componentPages, examplePages, open } from "./support";

const pages = [...componentPages, ...examplePages];
const FIELDS =
  'input:not([type="checkbox"], [type="radio"], [type="range"], [type="color"], [type="file"], [type="button"], [type="submit"], [type="reset"], [type="image"], [type="hidden"]), textarea, select, [contenteditable]:not([contenteditable="false"])';

async function fieldSizes(page: Page) {
  return page.evaluate((selector) => {
    return [...document.querySelectorAll(selector)].map((el) => ({
      field: `${el.tagName.toLowerCase()} "${el.getAttribute("aria-label") ?? el.getAttribute("placeholder") ?? el.id ?? ""}"`,
      size: parseFloat(getComputedStyle(el).fontSize),
    }));
  }, FIELDS);
}

test.describe("no zoom when a field takes focus on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  for (const path of pages) {
    test(path, async ({ page }) => {
      await open(page, path);
      const small = (await fieldSizes(page)).filter((f) => f.size < 16).map((f) => `${f.field} is ${f.size}px`);
      expect(small).toEqual([]);
    });
  }
});
