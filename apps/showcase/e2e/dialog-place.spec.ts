import { expect, test, type Page } from "@playwright/test";
import { atRest, stands } from "../../../packages/ui/test/stands";
import { hydrated, open } from "./support";

test.use({ reducedMotion: "no-preference" });

const box = (page: Page) => page.locator("[role=dialog][data-open], [role=alertdialog][data-open]").last();

async function example(page: Page, component: string, id: string) {
  await open(page, `/components/${component}/examples`);
  const trigger = page.locator(`#ex-${id} .pv-stage button`).first();
  await trigger.scrollIntoViewIfNeeded();
  await hydrated(page);
  return trigger;
}

/** Where a dialog has its place, whatever its motion does on the way there. */
async function place(page: Page) {
  await stands(box(page));
  return box(page).evaluate((el: HTMLElement) => ({
    top: el.offsetTop,
    height: el.offsetHeight,
    bottom: innerHeight - el.offsetTop - el.offsetHeight,
    offX: Math.abs(el.offsetLeft + el.offsetWidth / 2 - innerWidth / 2),
    offY: Math.abs(el.offsetTop + el.offsetHeight / 2 - innerHeight / 2),
  }));
}

for (const [component, id] of [
  ["alert-dialog", "delete"],
  ["dialog", "form"],
  ["dialog", "steps"],
  ["layer-dialog", "wizard"],
] as const)
  test(`${component} (${id}) is in the middle of the window from its first frame on`, async ({ page }) => {
    const trigger = await example(page, component, id);
    await page.evaluate(() => {
      const w = window as unknown as { off: number[] };
      w.off = [];
      const look = () => {
        const el = document.querySelector<HTMLElement>("[role=dialog][data-open], [role=alertdialog][data-open]");
        if (el) w.off.push(Math.abs(el.offsetTop + el.offsetHeight / 2 - innerHeight / 2));
        requestAnimationFrame(look);
      };
      look();
    });
    await trigger.click();
    const at = await place(page);
    expect(at.offX).toBeLessThanOrEqual(1);
    expect(at.offY).toBeLessThanOrEqual(1);
    const off = await page.evaluate(() => (window as unknown as { off: number[] }).off);
    expect(Math.max(...off)).toBeLessThanOrEqual(1);
  });

test("a dialog grows downwards from where it opened, rises only 24px over the window's edge, and a window of another size has it in its middle", async ({
  page,
}) => {
  await (await example(page, "dialog", "changing")).click();
  const more = box(page).getByRole("checkbox", { name: "Add them to projects now" });
  const opened = await place(page);
  await more.click();
  const grown = await place(page);
  expect(grown.height).toBeGreaterThan(opened.height + 40);
  expect(grown.top).toBe(opened.top);
  await more.click();
  expect((await place(page)).top).toBe(opened.top);

  // Room for what it holds now and for little more.
  await page.setViewportSize({ width: 1440, height: Math.max(opened.height + 80, grown.height + 50) });
  const low = await place(page);
  expect(low.offY).toBeLessThanOrEqual(1);
  await more.click();
  const risen = await place(page);
  expect(risen.top).toBeLessThan(low.top);
  expect(risen.bottom).toBe(24);
  expect(risen.height, "it rises before its body scrolls").toBe(grown.height);

  await page.setViewportSize({ width: 1000, height: 800 });
  const wide = await place(page);
  expect(wide.offX).toBeLessThanOrEqual(1);
  expect(wide.offY).toBeLessThanOrEqual(1);
});

test("in a low window a tall dialog keeps 24px to both edges, and in the app for Mac clear of the line of its buttons", async ({ page }) => {
  const trigger = await example(page, "dialog", "step-heights");
  await page.setViewportSize({ width: 1100, height: 420 });
  await trigger.click();
  await box(page).locator("[data-dialog-footer]").getByRole("button", { name: "Continue" }).click();
  await atRest(page);
  expect(await place(page)).toMatchObject({ top: 24, bottom: 24 });
  await page.evaluate(() => document.documentElement.style.setProperty("--k-shell-titlebar", "52px"));
  expect(await place(page)).toMatchObject({ top: 52, bottom: 24 });
});
