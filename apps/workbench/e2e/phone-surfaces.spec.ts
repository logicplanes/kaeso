import { expect, test } from "@playwright/test";
import { open } from "./support";

// Between two pixels: 2.625 is a common phone's, and no whole number of days fits its width.
test.use({ viewport: { width: 393, height: 852 }, hasTouch: true, isMobile: true, deviceScaleFactor: 2.625 });

test("a row of the phone's menu draws the dots of an Ü whole", async ({ page }) => {
  await open(page, "/components/phone-nav/examples");
  const name = page.locator(".phone-row-name").first();
  await name.scrollIntoViewIfNeeded();
  await name.evaluate((el) => (el.textContent = "ÜÖÄ"));
  const box = (await name.boundingBox())!;
  const drawn = () => page.screenshot({ clip: { x: box.x, y: box.y - 6, width: Math.min(box.width, 60), height: box.height + 6 } });
  const cut = await drawn();
  await name.evaluate((el) => (el.style.overflow = "visible"));
  expect(cut.equals(await drawn())).toBe(true);
});
