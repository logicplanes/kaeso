import { expect, test } from "@playwright/test";
import { CLEAR_SPACE } from "../../../packages/ui/test/clear-space";
import { componentPages, growToContent, open } from "./support";

const MARKS = ["button", "flow", "flow-canvas", "flow-workspace", "key-display", "model-picker", "provider-picker", "source-badge"];
const pages = componentPages.filter((path) => MARKS.some((slug) => path === `/components/${slug}`));

for (const [width, height] of [
  [390, 844],
  [1440, 900],
] as const) {
  test.describe(`the space around a mark that stands alone at ${width}px`, () => {
    test.use({ viewport: { width, height } });
    for (const path of pages)
      test(path, async ({ page }) => {
        await open(page, path);
        await growToContent(page, width);
        expect(await page.evaluate<string[]>(CLEAR_SPACE)).toEqual([]);
      });
  });
}
