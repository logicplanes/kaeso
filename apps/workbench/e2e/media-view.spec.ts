import { expect, test } from "@playwright/test";
import { open } from "./support";

const PORTRAIT = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="720" height="1180"><path fill="#9ab" d="M0 0h720v1180H0z"/></svg>')}`;

for (const [name, viewport] of [
  ["a computer", { width: 1440, height: 900 }],
  ["a phone", { width: 390, height: 844 }],
] as const) {
  test.describe(name, () => {
    test.use({ viewport });

    test("a picture is whole on its plate, and as large as the window lets it be once it is opened", async ({ page }) => {
      await open(page, "/components/media-response/examples");
      const plate = page.getByRole("button", { name: "View larger: A receipt from Northwind Labs" });
      const picture = plate.locator("img");
      // Higher than its plate: only its height holds it in there.
      await picture.evaluate((img: HTMLImageElement, src) => {
        img.src = src;
        return img.decode();
      }, PORTRAIT);
      const [outer, inner] = [(await plate.boundingBox())!, (await picture.boundingBox())!];
      expect(inner.y).toBeGreaterThanOrEqual(outer.y + 7.5);
      expect(inner.y + inner.height).toBeLessThanOrEqual(outer.y + outer.height - 7.5);
      expect(inner.width / inner.height).toBeCloseTo(720 / 1180, 1);

      await plate.focus();
      await page.keyboard.press("Enter");
      const opened = page.getByRole("dialog");
      await expect(opened.getByRole("img")).toBeFocused();
      const hidden = await opened.locator("[data-dialog-body]").evaluate((el) => el.scrollHeight - el.clientHeight);
      expect(hidden).toBeLessThanOrEqual(1);
      await page.keyboard.press("Escape");
      await expect(opened).toHaveCount(0);
      await expect(plate).toBeFocused();
    });

    test("a picture much higher than wide opens at its full width and scrolls by keyboard", async ({ page, browserName }) => {
      test.skip(browserName === "webkit", "The page also has a sound and a video, which WebKit plays only where the system brings the codecs.");
      await open(page, "/components/media-view/states");
      await page.locator('[data-states-theme="light"]').getByRole("button", { name: "View larger: A web page, from its top to its foot" }).click();
      const opened = page.getByRole("dialog", { name: "Page" });
      await expect(opened.getByRole("img")).toBeFocused();
      await page.keyboard.press("PageDown");
      await expect.poll(() => opened.locator("[data-dialog-body]").evaluate((el) => el.scrollTop)).toBeGreaterThan(100);
    });
  });
}
