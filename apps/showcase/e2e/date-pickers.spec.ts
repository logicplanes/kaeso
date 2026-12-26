import { expect, test, type Page } from "@playwright/test";
import { stands } from "../../../packages/ui/test/stands";
import { open, slowMachine } from "./support";

const pickers = [
  { trigger: { name: "Expires" }, chunk: /\/date-popup\.[\w-]+\.js$/, dialog: "Choose a date" },
  { trigger: { description: "Period" }, chunk: /\/range-popup\.[\w-]+\.js$/, dialog: "Choose a date range" },
] as const;

function boxesAfterPress(page: Page, dialog: string) {
  return page.evaluate(
    (label) =>
      new Promise<{ pressedFor: number; boxes: string[] }>((done) => {
        let pressed: number | undefined;
        let shown: number | undefined;
        let frame = 0;
        const boxes: string[] = [];
        document.addEventListener("pointerdown", () => (pressed ??= frame), { capture: true, once: true });
        const tick = () => {
          frame++;
          const popup = document.querySelector<HTMLElement>(`[role="dialog"][aria-label="${label}"]`);
          const positioner = popup?.closest('[role="presentation"][data-side]');
          if (popup && positioner) {
            shown ??= frame;
            const at = positioner.getBoundingClientRect();
            boxes.push(`${Math.round(at.x)},${Math.round(at.y)} ${Math.round(at.width)}x${Math.round(at.height)}`);
          }
          if (shown === undefined || frame - shown < 12) requestAnimationFrame(tick);
          else done({ pressedFor: shown - (pressed ?? shown), boxes });
        };
        requestAnimationFrame(tick);
      }),
    dialog,
  );
}

for (const picker of pickers) {
  test(`the date picker "${Object.values(picker.trigger)[0]}" on a slow machine loads while the page is idle and opens on the press`, async ({ page }) => {
    await slowMachine(page);
    const preloaded = page.waitForResponse(picker.chunk, { timeout: 15_000 });
    await open(page, "/components/date-picker/examples");
    await preloaded;
    const button = page.getByRole("button", { ...picker.trigger, exact: true }).first();
    await button.scrollIntoViewIfNeeded();
    const recording = boxesAfterPress(page, picker.dialog);
    await button.click();
    const { pressedFor, boxes } = await recording;
    expect(pressedFor, "frames between the press and the popover").toBeLessThanOrEqual(3);
    expect(boxes.filter((b) => b !== boxes[0])).toEqual([]);
  });

  test(`the date picker "${Object.values(picker.trigger)[0]}" pressed before it has loaded shows pressed, then opens whole`, async ({ page }) => {
    await slowMachine(page);
    let release!: () => void;
    const arrived = new Promise<void>((resolve) => (release = resolve));
    await page.route(picker.chunk, async (route) => {
      await arrived;
      await route.continue();
    });
    await page.goto("/components/date-picker/examples");
    const button = page.getByRole("button", { ...picker.trigger, exact: true }).first();
    await button.scrollIntoViewIfNeeded();
    await expect(page.locator("astro-island[ssr]", { has: button })).toHaveCount(0);
    await button.click();
    await expect(button).toHaveAttribute("aria-expanded", "true");
    await expect(page.getByRole("dialog", { name: picker.dialog })).toHaveCount(0);
    const recording = boxesAfterPress(page, picker.dialog);
    release();
    const { boxes } = await recording;
    expect(boxes.length).toBeGreaterThan(3);
    expect(boxes.filter((b) => b !== boxes[0])).toEqual([]);
  });
}

test("a range that goes on into the next month ends in round corners on a month's last day", async ({ page }) => {
  await open(page, "/components/date-picker/examples");
  await page.getByRole("button", { description: "Period" }).first().click();
  const dialog = page.getByRole("dialog", { name: "Choose a date range" });
  const day = (name: RegExp) => dialog.locator("td:not(.invisible)").getByRole("button", { name });
  await day(/September 20,/).click();
  await day(/October 5,/).click();
  // The hidden 1 October after it is a day of the range as well.
  const last = dialog.locator("td.k-range-middle:not(.invisible)").filter({ has: page.getByRole("button", { name: /September 30,/ }) });
  await stands(dialog);
  await expect(last).toHaveCSS("border-top-right-radius", "8px");
  const box = (await last.boundingBox())!;
  const beside = (x: number) => page.screenshot({ clip: { x: Math.ceil(box.x + box.width) + x, y: Math.round(box.y) + 12, width: 2, height: 12 } });
  expect((await beside(0)).equals(await beside(8)), "the plate begins right beside the day").toBe(true);
});
