import { expect, test, type Page } from "@playwright/test";
import { atRest, stands } from "../../../packages/ui/test/stands";
import { OFF_PLACE, WATCH_WINDOWS } from "../../../packages/ui/test/windows";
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

/**
 * From now on, how far the dialog's middle is from the window's in every painted frame, and how high it is. A frame measures
 * what grew as its last step, first for the dialog, then for this element, which is another size in each. A task after the
 * frame may come only once something new has arrived, and would read what is never painted: the dialog before it sets out.
 */
const watch = (page: Page) =>
  page.evaluate(() => {
    const w = window as unknown as { seen: { off: number; height: number }[] };
    w.seen = [];
    const probe = document.body.appendChild(document.createElement("i"));
    probe.style.cssText = "position: fixed; visibility: hidden; width: 1px; height: 1px";
    new ResizeObserver(() => {
      const r = document.querySelector("[role=dialog][data-open]")?.getBoundingClientRect();
      if (r) w.seen.push({ off: Math.abs(r.top + r.height / 2 - innerHeight / 2), height: r.height });
      requestAnimationFrame(() => (probe.style.height = probe.offsetHeight === 1 ? "2px" : "1px"));
    }).observe(probe);
  });
const seen = (page: Page) => page.evaluate(() => (window as unknown as { seen: { off: number; height: number }[] }).seen);

/** What a dialog holds gets this much higher, as when an answer or a list comes in. */
const arrives = (page: Page, height: number) =>
  box(page).evaluate((el, height) => {
    const body = el.querySelector("[data-dialog-body]") ?? el;
    const part = document.createElement("div");
    part.style.cssText = `height: ${height}px; flex: none`;
    (body.lastElementChild ?? body).append(part);
  }, height);

/** The same, with the dialog held `at` ms into the way it sets out on: a slow machine may paint no frame between its ends. */
async function setsOut(page: Page, height: number, at: number) {
  const held = box(page).evaluate(
    (el, at) =>
      new Promise<{ ways: { duration: unknown; heights: number[] }[]; height: number; off: number }>((resolve) => {
        const out = new MutationObserver(() => {
          out.disconnect();
          const ways = el.getAnimations().map((way) => {
            way.pause();
            way.currentTime = at;
            const effect = way.effect as KeyframeEffect;
            return { duration: effect.getTiming().duration, heights: effect.getKeyframes().map((k) => parseFloat(String(k.height))) };
          });
          const r = el.getBoundingClientRect();
          resolve({ ways, height: r.height, off: Math.abs(r.top + r.height / 2 - innerHeight / 2) });
        });
        out.observe(el, { attributeFilter: ["data-resizing"] });
      }),
    at,
  );
  await arrives(page, height);
  return held;
}

for (const [component, id] of [
  ["alert-dialog", "delete"],
  ["dialog", "form"],
  ["step-dialog", "list"],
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

test("a dialog is in the middle in every frame while it grows and shrinks, after typing and pressing in it too, and in a window of another size", async ({
  page,
}) => {
  await (await example(page, "dialog", "changing")).click();
  const opened = await place(page);
  await watch(page);
  await box(page).getByRole("textbox", { name: "Email address" }).pressSequentially("ana@northwind.example");
  let from = opened.height;
  // The second comes while the first is on its way, and goes on from there.
  for (const height of [40, 160]) {
    const { ways, ...at } = await setsOut(page, height, 60);
    expect(ways).toEqual([{ duration: 200, heights: [expect.closeTo(from, 0), expect.any(Number)] }]);
    expect(at.height, "it moves there").toBeGreaterThan(from + 1);
    expect(at.height, "it moves there").toBeLessThan(ways[0]!.heights[1]! - 1);
    expect(at.off).toBeLessThanOrEqual(1);
    from = at.height;
  }
  await box(page).evaluate((el) => el.getAnimations().forEach((way) => way.play()));
  const grown = await place(page);
  const growing = (await seen(page)).map((f) => f.height);
  expect(growing, "both changes are one way up").toEqual(growing.toSorted((a, b) => a - b));
  expect(grown.height).toBeGreaterThan(opened.height + 200);
  await box(page).getByRole("checkbox", { name: "Add them to projects now" }).click();
  expect((await place(page)).height).toBeGreaterThan(grown.height + 40);
  await box(page).getByRole("checkbox", { name: "Add them to projects now" }).click();
  expect((await place(page)).height).toBe(grown.height);
  expect(Math.max(...(await seen(page)).map((f) => f.off))).toBeLessThanOrEqual(1);

  for (const size of [
    { width: 1440, height: grown.height + 50 },
    { width: 1000, height: 800 },
  ]) {
    await page.setViewportSize(size);
    const at = await place(page);
    expect(at.offX).toBeLessThanOrEqual(1);
    expect(at.offY).toBeLessThanOrEqual(1);
    expect(at.height).toBe(grown.height);
  }
});

test("what is pressed stays under the pointer when something arrives meanwhile, and gets its click", async ({ page }) => {
  for (const reducedMotion of ["no-preference", "reduce"] as const) {
    await page.emulateMedia({ reducedMotion });
    await (await example(page, "dialog", "changing")).click();
    const opened = await place(page);
    const check = box(page).getByRole("checkbox", { name: "Add them to projects now" });
    const at = async () => (await check.boundingBox())!.y;
    const before = await at();
    await check.hover();
    await page.mouse.down();
    await arrives(page, 160);
    await page.waitForTimeout(400);
    expect(Math.abs((await at()) - before)).toBeLessThanOrEqual(1);
    await page.mouse.up();
    await expect(check).toBeChecked();
    const grown = await place(page);
    expect(grown.height).toBeGreaterThan(opened.height + 160);
    expect(grown.offY).toBeLessThanOrEqual(1);
  }
});

test("a list open from a field in it goes with the field when something arrives", async ({ page }) => {
  await (await example(page, "step-dialog", "result")).click();
  await place(page);
  await box(page).getByRole("textbox", { name: "Name" }).fill("checkout-web");
  await box(page).getByRole("button", { name: "Continue" }).click();
  await place(page);
  const field = box(page).getByRole("combobox", { name: "Expires" });
  await field.click();
  const list = page.locator("[data-select-popup]");
  await stands(list);
  const apart = async () => (await list.boundingBox())!.y - (await field.boundingBox())!.y;
  const [before, top] = [await apart(), (await field.boundingBox())!.y];
  await arrives(page, 160);
  await expect.poll(async () => (await field.boundingBox())!.y).toBeLessThan(top - 40);
  await expect.poll(async () => Math.abs((await apart()) - before)).toBeLessThanOrEqual(1);
});

test("in a low window a tall dialog keeps 24px to both edges, and in the app for Mac clear of the line of its buttons", async ({ page }) => {
  const trigger = await example(page, "step-dialog", "step-heights");
  await page.setViewportSize({ width: 1100, height: 420 });
  await trigger.click();
  await box(page).locator("[data-dialog-footer]").getByRole("button", { name: "Continue" }).click();
  await atRest(page);
  expect(await place(page)).toMatchObject({ top: 24, bottom: 24 });
  await page.evaluate(() => document.documentElement.style.setProperty("--k-shell-titlebar", "52px"));
  expect(await place(page)).toMatchObject({ top: 52, bottom: 52 });
});

const PAGES = ["alert-dialog", "dialog", "step-dialog", "dialog-scope", "command-palette"];

for (const screen of [
  { name: "a computer", width: 1440, height: 900, touch: false },
  { name: "a low window", width: 1100, height: 560, touch: false },
  { name: "a narrow window", width: 600, height: 460, touch: false },
  { name: "a tablet", width: 820, height: 1180, touch: true },
  { name: "a phone", width: 390, height: 844, touch: true },
])
  test.describe(screen.name, () => {
    test.use({ viewport: { width: screen.width, height: screen.height }, hasTouch: screen.touch });

    test("every example's window has its place, also once something was typed in it and it has grown", async ({ page }) => {
      const off: string[] = [];
      await page.exposeFunction(OFF_PLACE, (message: string) => off.push(message));
      await page.addInitScript({ content: WATCH_WINDOWS });
      let opened = 0;
      for (const component of PAGES) {
        await open(page, `/components/${component}/examples`);
        const examples = await page.locator("[id^=ex-]:has(.pv-stage button):not(:has(.pv-stage :is([data-dialog-frame], [data-answers])))").evaluateAll((all) => all.map((el) => ({ id: el.id, buttons: el.querySelectorAll(".pv-stage button").length })));
        // Counted before the first window opens: an example's window stands in its stage, with buttons of its own until it has closed.
        for (const { id, buttons } of examples)
          for (let i = 0; i < buttons; i++) {
            const trigger = page.locator(`#${id} .pv-stage button`).nth(i);
            await trigger.scrollIntoViewIfNeeded();
            await hydrated(page);
            await trigger.click();
            await stands(box(page));
            await page.keyboard.press("Shift");
            await arrives(page, 120);
            await atRest(page);
            await page.waitForTimeout(300);
            opened++;
            await page.keyboard.press("Escape");
            await expect(page.locator("[role=dialog], [role=alertdialog]"), `${component}, ${id}: closed and gone`).toHaveCount(0);
          }
      }
      expect(opened).toBeGreaterThan(8);
      expect(off).toEqual([]);
    });
  });

for (const { name, rule, says } of [
  { name: "from the start", rule: "[role=dialog] { left: 12px }", says: /^the window “Invite member” is 12px beside the middle/ },
  { name: "only once it has grown after typing", rule: ".dialog-middle { justify-content: flex-start; padding-top: var(--at) }", says: /px below the middle/ },
])
  test(`a window beside its place ${name} is told`, async ({ page }) => {
    const off: string[] = [];
    await page.exposeFunction(OFF_PLACE, (message: string) => off.push(message));
    await page.addInitScript({ content: WATCH_WINDOWS });
    await (await example(page, "dialog", "changing")).click();
    const { top } = await place(page);
    await page.evaluate(
      ({ rule, top }) => {
        document.documentElement.style.setProperty("--at", `${top}px`);
        const sheet = new CSSStyleSheet();
        sheet.replaceSync(rule);
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
      },
      { rule, top },
    );
    if (name !== "from the start") {
      await box(page).getByRole("textbox", { name: "Email address" }).pressSequentially("ana");
      await page.waitForTimeout(300);
      expect(off).toEqual([]);
      await arrives(page, 160);
    }
    await expect.poll(() => off).toEqual([expect.stringMatching(says)]);
  });
