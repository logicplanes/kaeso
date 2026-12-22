import { expect, test, type Page } from "@playwright/test";
import { holdClock, open } from "./support";

test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, reducedMotion: "no-preference" });

async function finger(page: Page) {
  const cdp = await page.context().newCDPSession(page);
  const y = 420;
  return {
    down: (x: number) => cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] }),
    move: (x: number) => cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ x, y }] }),
    up: () => cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] }),
  };
}

test("the phone navigation follows a finger toward its edge, stays when the finger comes back and closes on a swipe", async ({ page }) => {
  await open(page, "/");
  const toggle = page.locator("[data-open-nav]").first();
  await toggle.tap();
  const sheet = page.locator("[data-nav-sheet]");
  await expect(sheet).toBeVisible();
  await sheet.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
  const touch = await finger(page);

  await touch.down(200);
  await touch.move(180);
  await touch.move(150);
  await expect.poll(() => sheet.evaluate((el) => el.style.transform)).toBe("translateX(-50px)");
  await touch.move(200);
  await touch.up();
  await expect.poll(() => sheet.evaluate((el) => el.style.transform)).toBe("");
  await expect(sheet).toBeVisible();

  await touch.down(200);
  for (const x of [170, 130, 90, 50]) await touch.move(x);
  await touch.up();
  await expect(sheet).toHaveCount(0);
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
});

test("a toast waits while the tab is hidden and leaves once it has been back for the rest of its time", async ({ page }) => {
  await open(page, "/components/toast/examples");
  await holdClock(page);
  await page.getByRole("button", { name: "Copy key" }).first().click();
  const shown = page.locator(".k-toast", { hasText: "Key copied" });
  await expect(shown).toBeVisible();
  await page.clock.runFor(1000);
  const visibility = (state: "hidden" | "visible") =>
    page.evaluate((s) => {
      Object.defineProperty(document, "visibilityState", { configurable: true, get: () => s });
      document.dispatchEvent(new Event("visibilitychange"));
    }, state);
  await visibility("hidden");
  await page.clock.runFor(60_000);
  await expect(shown).toBeVisible();
  await visibility("visible");
  await page.clock.runFor(3000);
  await expect(shown).toBeVisible();
  await page.clock.runFor(2500);
  await page.clock.resume();
  await expect(shown).toHaveCount(0);
});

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
