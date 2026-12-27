import { expect, test, type Page } from "@playwright/test";
import { open, slowMachine } from "./support";

interface Frame {
  box: string;
  header: boolean;
  moving: boolean;
}

const cases = [
  { path: "/components/menu", trigger: { name: "Move to project" }, header: false },
  { path: "/components/sidebar", trigger: { description: "Switch project" }, header: false },
  { path: "/components/sidebar", trigger: { description: "Switch or open settings" }, header: true },
] as const;

test.use({ reducedMotion: "no-preference" });

for (const menu of cases) {
  test(`${menu.path} "${Object.values(menu.trigger)[0]}" opens in place`, async ({ page }) => {
    await open(page, menu.path);
    const trigger = page.getByRole("button", { ...menu.trigger, exact: true }).first();
    await trigger.scrollIntoViewIfNeeded();
    const recording = page.evaluate(
      () =>
        new Promise<Frame[]>((done) => {
          const frames: Frame[] = [];
          const start = performance.now();
          const tick = () => {
            const list = document.querySelector<HTMLElement>('[data-side] [role="menu"]');
            const positioner = list?.closest('[role="presentation"][data-side]');
            const popup = positioner && [...positioner.children].find((el): el is HTMLElement => el instanceof HTMLElement && el.contains(list));
            if (list && positioner && popup) {
              const at = positioner.getBoundingClientRect();
              const cs = getComputedStyle(popup);
              frames.push({
                box: `${Math.round(at.x)},${Math.round(at.y)} ${Math.round(at.width)}x${Math.round(at.height)}, popup ${popup.offsetLeft},${popup.offsetTop} ${popup.offsetWidth}x${popup.offsetHeight}, list ${list.offsetWidth}x${list.offsetHeight}, ${list.querySelectorAll('[role^="menuitem"]').length} items`,
                header: popup !== list,
                moving: Number(cs.opacity) < 1 || cs.transform !== "none",
              });
            }
            if (performance.now() - start < 700) requestAnimationFrame(tick);
            else done(frames);
          };
          requestAnimationFrame(tick);
        }),
    );
    await trigger.click();
    const frames = await recording;
    expect(frames.length, "frames with the menu shown").toBeGreaterThanOrEqual(4);
    const [first] = frames;
    const last = frames.at(-1)?.box;
    expect(first?.header, "a header beside the items").toBe(menu.header);
    expect(first?.moving, "open motion in the first frame").toBe(true);
    expect(frames.filter((f) => f.box !== last).map((f) => f.box)).toEqual([]);
  });
}

test("menus drawn open on their page take neither the focus nor the page's place", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 500 });
  await open(page, "/components/menu");
  await page.getByRole("heading", { name: "States" }).scrollIntoViewIfNeeded();
  await expect(page.getByRole("listbox", { name: "Add filter" }).first()).toBeVisible();
  await page.getByRole("heading", { level: 1 }).scrollIntoViewIfNeeded();
  await page.reload();
  await expect(page.getByRole("menuitem", { name: "Archive key" }).first()).toBeVisible();
  await expect(page.getByRole("heading", { level: 1 })).toBeInViewport();
  await expect(page.locator("body")).toBeFocused();
});

test("a row's menu opens at the pointer with the right button, and what can't be undone stands apart in it", async ({ page }) => {
  await open(page, "/components/menu/examples");
  const row = page.locator("div.hairline-b", { hasText: "checkout-worker" });
  await row.scrollIntoViewIfNeeded();
  const at = await row.boundingBox();
  await row.click({ button: "right", position: { x: 120, y: 20 } });
  const menu = page.locator('[data-side] [role="menu"], [data-side][role="menu"]');
  await expect(menu).toBeVisible();
  const box = await menu.boundingBox();
  expect(Math.abs((box?.x ?? 0) - (at?.x ?? 0) - 120)).toBeLessThan(8);
  const [copy, archive] = await Promise.all(["Copy key id", "Archive key"].map((name) => menu.getByRole("menuitem", { name }).boundingBox()));
  expect((archive?.y ?? 0) - (copy?.y ?? 0) - (copy?.height ?? 0)).toBe(8);
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
});

const SIDEBAR_MENU = /\/sidebar-menu\.[\w-]+\.js$/;

function boxesAfterPress(page: Page) {
  return page.evaluate(
    () =>
      new Promise<{ pressedFor: number; boxes: string[] }>((done) => {
        let pressed: number | undefined;
        let shown: number | undefined;
        let frame = 0;
        const boxes: string[] = [];
        document.addEventListener("pointerdown", () => (pressed ??= frame), { capture: true, once: true });
        const tick = () => {
          frame++;
          const list = document.querySelector<HTMLElement>('[role="menu"]');
          const positioner = list?.closest('[role="presentation"][data-side]');
          if (list && positioner) {
            shown ??= frame;
            const at = positioner.getBoundingClientRect();
            boxes.push(`${Math.round(at.x)},${Math.round(at.y)} ${Math.round(at.width)}x${Math.round(at.height)}, ${list.querySelectorAll('[role^="menuitem"]').length} items`);
          }
          if (shown === undefined || frame - shown < 12) requestAnimationFrame(tick);
          else done({ pressedFor: shown - (pressed ?? shown), boxes });
        };
        requestAnimationFrame(tick);
      }),
  );
}

for (const trigger of ["Switch project", "Switch or open settings"]) {
  test(`the sidebar menu "${trigger}" on a slow machine loads while the page is idle and opens on the press`, async ({ page }) => {
    await slowMachine(page);
    const preloaded = page.waitForResponse(SIDEBAR_MENU, { timeout: 15_000 });
    await open(page, "/components/sidebar");
    await preloaded;
    const button = page.getByRole("button", { description: trigger, exact: true }).first();
    await button.scrollIntoViewIfNeeded();
    const recording = boxesAfterPress(page);
    await button.click();
    const { pressedFor, boxes } = await recording;
    expect(pressedFor, "frames between the press and the menu").toBeLessThanOrEqual(3);
    expect(boxes.filter((b) => b !== boxes[0])).toEqual([]);
  });

  test(`the sidebar menu "${trigger}" pressed before it has loaded shows pressed, then opens whole`, async ({ page }) => {
    await slowMachine(page);
    let release!: () => void;
    const arrived = new Promise<void>((resolve) => (release = resolve));
    await page.route(SIDEBAR_MENU, async (route) => {
      await arrived;
      await route.continue();
    });
    await page.goto("/components/sidebar");
    const button = page.getByRole("button", { description: trigger, exact: true }).first();
    await button.scrollIntoViewIfNeeded();
    await expect(page.locator("astro-island[ssr]", { has: button })).toHaveCount(0);
    await button.click();
    await expect(button).toHaveAttribute("aria-expanded", "true");
    await expect(page.getByRole("menu")).toHaveCount(0);
    const recording = boxesAfterPress(page);
    release();
    const { boxes } = await recording;
    expect(boxes.length).toBeGreaterThan(3);
    expect(boxes.filter((b) => b !== boxes[0])).toEqual([]);
  });
}
