import { expect, test, type Page } from "@playwright/test";
import { open } from "./support";

/** Where the mark stands in each frame after the choice changes, measured from the track's edge. */
async function places(page: Page, act: () => Promise<void>) {
  const group = page.getByRole("radiogroup", { name: "Period" }).first();
  await group.evaluate((track) => {
    const mark = track.querySelector(":scope > [aria-hidden]")!;
    const seen: number[] = [];
    const look = () => {
      const x = Math.round(mark.getBoundingClientRect().x - track.getBoundingClientRect().x);
      if (seen.at(-1) !== x) seen.push(x);
      requestAnimationFrame(look);
    };
    look();
    Object.assign(window, { seen });
  });
  await act();
  await page.waitForTimeout(500);
  return page.evaluate(() => (window as unknown as { seen: number[] }).seen);
}

test.describe("the mark of Segmented", () => {
  test.use({ reducedMotion: "no-preference" });
  test("slides for a press and stands there at once for a key", async ({ page }) => {
    await open(page, "/components/segmented");
    const group = page.getByRole("radiogroup", { name: "Period" }).first();
    await group.getByRole("radio").first().click();
    await page.waitForTimeout(400);
    expect(await places(page, () => page.keyboard.press("ArrowRight"))).toHaveLength(2);
    expect((await places(page, () => group.getByRole("radio").last().click())).length).toBeGreaterThan(3);
  });
});

test.describe("Segmented under a finger", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  test("gives each icon 44px of its own", async ({ page }) => {
    await open(page, "/components/segmented");
    const icons = page.getByRole("radiogroup", { name: "View" }).filter({ has: page.locator('[aria-label="List"]') });
    await icons.scrollIntoViewIfNeeded();
    const own = await icons.getByRole("radio").evaluateAll((els) =>
      els.map((el) => {
        const { left, right, top, height } = el.getBoundingClientRect();
        let px = 0;
        for (let x = left + 0.5; x < right; x++) if (document.elementFromPoint(x, top + height / 2)?.closest('[role="radio"]') === el) px++;
        return px;
      }),
    );
    expect(own).toEqual([44, 44]);
    // A quick second tap is a tap, not a zoom.
    expect(await icons.getByRole("radio").evaluateAll((els) => els.map((el) => getComputedStyle(el).touchAction))).toEqual(["manipulation", "manipulation"]);
  });
});
