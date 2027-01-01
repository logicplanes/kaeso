import { expect, test } from "@playwright/test";
import { open } from "./support";

test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, reducedMotion: "no-preference" });

test("a fresh table row fades a fill under its cells by its opacity, which the compositor runs, and never animates its own colour", async ({ page }) => {
  await open(page, "/components/data-table/states");
  const row = page.locator("[role=row][data-fresh]").first();
  const animated = await row.evaluate((el) => {
    el.removeAttribute("data-fresh");
    void (el as HTMLElement).offsetWidth;
    el.setAttribute("data-fresh", "");
    return document
      .getAnimations()
      .map((a) => a.effect as KeyframeEffect)
      .filter((e) => e.target === el)
      .map((e) => ({
        on: e.pseudoElement ?? "row",
        what: [...new Set(e.getKeyframes().flatMap((k) => Object.keys(k).filter((p) => !["offset", "computedOffset", "easing", "composite"].includes(p))))],
      }));
  });
  expect(animated).toEqual([{ on: "::before", what: ["opacity"] }]);
});
