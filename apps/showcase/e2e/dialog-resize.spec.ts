import { readFileSync } from "node:fs";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { atRest } from "../../../packages/ui/test/stands";
import { hydrated, open } from "./support";

test.use({ reducedMotion: "no-preference" });

const policy = readFileSync(new URL("../dist/csp.txt", import.meta.url), "utf8").trim();

test.beforeEach(async ({ page }) => {
  await page.route("**/*", async (route) => {
    if (route.request().resourceType() !== "document") return route.continue();
    const response = await route.fetch();
    return route.fulfill({ response, headers: { ...response.headers(), "content-security-policy": policy } });
  });
  await page.addInitScript(() => {
    const w = window as unknown as { reported: string[] };
    w.reported = [];
    addEventListener("error", (e) => w.reported.push(e.message));
    document.addEventListener("securitypolicyviolation", (e) => w.reported.push(`${e.effectiveDirective} ${e.blockedURI} ${e.sample}`));
  });
});
test.afterEach(async ({ page }) => {
  expect(await page.evaluate(() => (window as unknown as { reported: string[] }).reported)).toEqual([]);
});

interface Sample {
  t: number;
  w: number;
  h: number;
  cx: number;
  cy: number;
  top: number;
  bottom: number;
}

// Under 640px a dialog stands on the foot of the screen, whatever its anchor beyond that.
const PHONE = 640;

const popup = (page: Page) => page.locator("[role=dialog]").filter({ has: page.locator("[data-dialog-frame]") });

async function openExample(page: Page, id: string, component = "dialog") {
  await open(page, `/components/${component}/examples`);
  const trigger = page.locator(`#ex-${id} .pv-stage button`).first();
  await trigger.scrollIntoViewIfNeeded();
  await hydrated(page);
  await trigger.click();
  const dialog = popup(page);
  await expect(dialog).toBeVisible();
  await atRest(page);
  return dialog;
}

async function record(page: Page, act: () => Promise<void>): Promise<Sample[]> {
  await page.evaluate(() => {
    const w = window as unknown as { samples: Sample[]; recording: boolean };
    const box = [...document.querySelectorAll<HTMLElement>("[role=dialog]")].find((d) => d.querySelector("[data-dialog-frame]"));
    w.samples = [];
    w.recording = true;
    const painted = new MessageChannel();
    const sample = () => {
      if (!box || !w.recording) return;
      const r = box.getBoundingClientRect();
      w.samples.push({ t: Number(document.timeline.currentTime), w: r.width, h: r.height, cx: r.left + r.width / 2 - innerWidth / 2, cy: r.top + r.height / 2 - innerHeight / 2, top: r.top, bottom: innerHeight - r.bottom });
      requestAnimationFrame(() => painted.port2.postMessage(null));
    };
    painted.port1.onmessage = sample;
    sample();
  });
  await act();
  await atRest(page);
  return page.evaluate(() => {
    const w = window as unknown as { samples: Sample[]; recording: boolean };
    w.recording = false;
    return w.samples;
  });
}

async function geometry(dialog: Locator) {
  return dialog.evaluate((box, phone) => {
    const frame = box.querySelector<HTMLElement>("[data-dialog-frame]")!;
    const body = frame.querySelector<HTMLElement>(":scope > [data-dialog-body]");
    let content = 0;
    for (const part of frame.children) content += part === body ? body.scrollHeight : part.getBoundingClientRect().height;
    const r = box.getBoundingClientRect();
    return {
      height: r.height,
      width: r.width,
      natural: Math.min(content, parseFloat(getComputedStyle(box).maxHeight)),
      cx: r.left + r.width / 2 - innerWidth / 2,
      cy: r.top + r.height / 2 - innerHeight / 2,
      top: r.top,
      bottom: innerHeight - r.bottom,
      phone: innerWidth < phone,
      inline: box.style.height + box.style.width + box.style.minHeight + frame.style.height + frame.style.minHeight,
      scrolled: scrollY,
    };
  }, PHONE);
}

const isPhone = (page: Page) => (page.viewportSize()?.width ?? PHONE) < PHONE;
// How far a phone's sheet floats over the screen's foot.
const FLOAT = 8;

async function anchoredAtNaturalSize(page: Page, dialog: Locator) {
  const g = await geometry(dialog);
  if (g.phone) {
    expect(Math.abs(g.bottom - FLOAT)).toBeLessThanOrEqual(1);
    expect(g.top).toBeGreaterThanOrEqual(23);
  } else {
    expect(g.top).toBeGreaterThanOrEqual(23);
    expect(g.bottom).toBeGreaterThanOrEqual(23);
  }
  expect(Math.abs(g.cx)).toBeLessThanOrEqual(1);
  expect(Math.abs(g.height - g.natural)).toBeLessThanOrEqual(1);
  expect(g.inline).toBe("");
  await expect(dialog).not.toHaveAttribute("data-resizing");
  return g;
}

/** While what a dialog holds grows or shrinks its head stands still, on a phone its foot. */
function expectAnchoredThroughout(page: Page, samples: Sample[]) {
  const phone = isPhone(page);
  expect(samples.length).toBeGreaterThan(3);
  for (const s of samples) {
    expect(Math.abs(phone ? s.bottom - FLOAT : s.top - samples[0]!.top)).toBeLessThanOrEqual(1);
    expect(Math.abs(s.cx)).toBeLessThanOrEqual(1);
  }
}

/** Another step takes the dialog to the middle of the window, one way and in step with its size; on a phone its foot stands still. */
function expectTurned(page: Page, samples: Sample[]) {
  if (isPhone(page)) return expectAnchoredThroughout(page, samples);
  const [first, last] = [samples[0]!, samples.at(-1)!];
  expect(samples.length).toBeGreaterThan(3);
  expect(Math.abs(last.cy)).toBeLessThanOrEqual(page.viewportSize()!.height / 20);
  for (const s of samples) {
    const way = last.h === first.h ? 1 : (s.h - first.h) / (last.h - first.h);
    expect(Math.abs(s.top - (first.top + way * (last.top - first.top)))).toBeLessThanOrEqual(2);
    expect(Math.abs(s.cx)).toBeLessThanOrEqual(1);
  }
}

function expectSmooth(samples: Sample[], key: "h" | "w", distance?: number) {
  const values = samples.map((s) => s[key]);
  const span = distance ?? Math.max(...values) - Math.min(...values);
  expect(span).toBeGreaterThan(8);
  const trace = samples.map((x) => `${Math.round(x.t)}:${Math.round(x[key])}`).join(" ");
  let base = samples[0];
  let last = samples[0];
  for (const s of samples.slice(1)) {
    if (!base || !last) break;
    if (s.t > last.t) base = last;
    expect(Math.abs(s[key] - base[key]), trace).toBeLessThanOrEqual(span * Math.min(1, 0.25 + Math.max(s.t - base.t, 1000 / 60) / 40) + 2);
    last = s;
  }
  expect(new Set(values.map(Math.round)).size).toBeGreaterThan(3);
}

const press = (dialog: Locator, name: string) => dialog.locator("[data-dialog-footer]").getByRole("button", { name, exact: true }).click();

for (const viewport of [
  { name: "desktop", width: 1440, height: 900 },
  { name: "phone", width: 375, height: 812 },
]) {
  for (const colorScheme of ["light", "dark"] as const) {
    test.describe(`${viewport.name}, ${colorScheme}`, () => {
      test.use({ viewport: { width: viewport.width, height: viewport.height }, colorScheme, hasTouch: viewport.name === "phone" });

      test("a step dialog stands in the middle, or on a phone at the foot, while it grows to a taller step and shrinks back to a shorter one", async ({ page }) => {
        const dialog = await openExample(page, "step-heights", "step-dialog");
        const first = await anchoredAtNaturalSize(page, dialog);
        const grow = await record(page, () => press(dialog, "Continue"));
        expectTurned(page, grow);
        expectSmooth(grow, "h");
        const second = await anchoredAtNaturalSize(page, dialog);
        expect(second.height).toBeGreaterThan(first.height + 40);
        const shrink = await record(page, () => press(dialog, "Back"));
        expectTurned(page, shrink);
        expectSmooth(shrink, "h");
        const back = await anchoredAtNaturalSize(page, dialog);
        expect(Math.abs(back.height - first.height)).toBeLessThanOrEqual(1);
        expect(Math.abs(back.top - first.top)).toBeLessThanOrEqual(1);
      });

      test("a grow interrupted by a shrink turns around from the size it reached, without a jump", async ({ page }) => {
        const dialog = await openExample(page, "step-heights", "step-dialog");
        const first = await anchoredAtNaturalSize(page, dialog);
        await record(page, () => press(dialog, "Continue"));
        const second = await anchoredAtNaturalSize(page, dialog);
        await record(page, () => press(dialog, "Back"));
        const samples = await record(page, () =>
          dialog.evaluate(async (box) => {
            const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
            const button = (name: string) => [...box.querySelectorAll<HTMLElement>("[data-dialog-footer] button")].find((b) => b.innerText.trim() === name)!;
            button("Continue").click();
            for (let i = 0; i < 4; i++) await frame();
            button("Back").click();
          }),
        );
        for (const s of samples) {
          expect(s.top).toBeGreaterThanOrEqual(Math.min(first.top, second.top) - 1);
          expect(s.top).toBeLessThanOrEqual(Math.max(first.top, second.top) + 1);
        }
        expectSmooth(samples, "h", second.height - first.height);
        const end = await anchoredAtNaturalSize(page, dialog);
        expect(Math.abs(end.height - first.height)).toBeLessThanOrEqual(1);
        expect(Math.abs(end.top - first.top)).toBeLessThanOrEqual(1);
      });

      test("a step taller than the screen keeps the header and footer on screen and scrolls its body, not the page", async ({ page }) => {
        const dialog = await openExample(page, "step-heights", "step-dialog");
        await record(page, () => press(dialog, "Continue"));
        await record(page, () => press(dialog, "Continue"));
        const tall = await anchoredAtNaturalSize(page, dialog);
        await expect(dialog.getByRole("heading", { name: "Add limit" })).toBeInViewport();
        await expect(dialog.locator("[data-dialog-footer]")).toBeInViewport();
        const body = dialog.locator("[data-dialog-body]");
        expect(await body.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
        await body.hover();
        await page.mouse.wheel(0, 400);
        await expect.poll(() => body.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
        expect(await page.evaluate(() => scrollY)).toBe(tall.scrolled);
        const shrink = await record(page, () => press(dialog, "Back"));
        expectTurned(page, shrink);
        await anchoredAtNaturalSize(page, dialog);
      });

      test("a second quick press on the main button is no answer to the step that is still arriving", async ({ page }) => {
        const dialog = await openExample(page, "result", "step-dialog");
        await dialog.getByRole("textbox", { name: "Name" }).fill("checkout-web");
        const samples = await record(page, () =>
          dialog.evaluate(async (box) => {
            const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
            const button = (name: string) => [...box.querySelectorAll<HTMLElement>("[data-dialog-footer] button")].find((b) => b.innerText.trim() === name);
            button("Continue")?.click();
            for (let i = 0; i < 3; i++) await frame();
            button("Create key")?.click();
          }),
        );
        expectTurned(page, samples);
        await expect(dialog, "the last step is there to be read").toHaveAccessibleName("Create key");
        await press(dialog, "Create key");
        await expect(dialog).toHaveAccessibleName("Key created");
      });

      test("the result of the last step takes the steps' place in the same dialog, wider, in the middle", async ({ page }) => {
        const dialog = await openExample(page, "result", "step-dialog");
        await dialog.getByRole("textbox", { name: "Name" }).fill("checkout-web");
        await record(page, () => press(dialog, "Continue"));
        const before = await anchoredAtNaturalSize(page, dialog);
        const morph = await record(page, () => press(dialog, "Create key"));
        expectTurned(page, morph);
        expectSmooth(morph, "h");
        if (viewport.width > 760) expectSmooth(morph, "w");
        await expect(dialog).toHaveAccessibleName("Key created");
        const after = await anchoredAtNaturalSize(page, dialog);
        expect(after.height).toBeGreaterThan(before.height);
        if (viewport.width > 760) expect(after.width).toBe(720);
        // The key is shown once, so the keyboard stands on the button that copies it.
        await expect(dialog.getByRole("button", { name: "Copy key" })).toBeFocused();
      });

      test("a dialog whose content grows and shrinks, an error and revealed fields, keeps its head, or on a phone its foot, at its content's height", async ({ page }) => {
        const dialog = await openExample(page, "changing");
        const first = await anchoredAtNaturalSize(page, dialog);
        const error = await record(page, () => press(dialog, "Send invitation"));
        expectAnchoredThroughout(page, error);
        await expect(dialog.getByText("Enter a full address, like ana@northwind.example")).toBeVisible();
        const withError = await anchoredAtNaturalSize(page, dialog);
        expect(withError.height).toBeGreaterThanOrEqual(first.height);
        const reveal = await record(page, () => dialog.getByRole("checkbox", { name: "Add them to projects now" }).click());
        expectAnchoredThroughout(page, reveal);
        expectSmooth(reveal, "h");
        const revealed = await anchoredAtNaturalSize(page, dialog);
        expect(revealed.height).toBeGreaterThan(withError.height + 40);
        await dialog.getByRole("textbox", { name: "Email address" }).fill("ana@northwind.example");
        const hide = await record(page, () => dialog.getByRole("checkbox", { name: "Add them to projects now" }).click());
        expectAnchoredThroughout(page, hide);
        expectSmooth(hide, "h");
        const last = await anchoredAtNaturalSize(page, dialog);
        expect(last.height).toBeLessThan(withError.height + 1);
      });
    });
  }
}

interface Ride {
  apart: number;
  frames: number;
}

// In every frame while the box resizes after the action: how far the foot gets from the edge it stands on.
async function footDuring(page: Page, dialog: Locator, act: () => Promise<unknown>): Promise<Ride> {
  await dialog.evaluate((box) => {
    const w = window as unknown as { gaps: { gap: number; resizing: boolean }[]; riding: boolean };
    w.gaps = [];
    w.riding = true;
    const sample = () => {
      if (!w.riding) return;
      const foot = box.querySelector("[data-dialog-footer]")?.getBoundingClientRect();
      if (foot) w.gaps.push({ gap: Math.abs(box.getBoundingClientRect().bottom - foot.bottom), resizing: box.hasAttribute("data-resizing") });
      requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
  });
  await act();
  await atRest(page);
  return page.evaluate(() => {
    const w = window as unknown as { gaps: { gap: number; resizing: boolean }[]; riding: boolean };
    w.riding = false;
    const resizing = w.gaps.filter((s) => s.resizing);
    return { apart: Math.max(0, ...resizing.map((s) => s.gap)), frames: resizing.length };
  });
}

for (const viewport of [
  { name: "desktop", width: 1440, height: 900 },
  { name: "phone", width: 375, height: 812 },
]) {
  test.describe(viewport.name, () => {
    test.use({ viewport: { width: viewport.width, height: viewport.height }, hasTouch: viewport.name === "phone" });

    test("the result's footer stands on the dialog's edge in every frame while the dialog grows into the result", async ({ page }) => {
      const dialog = await openExample(page, "result", "step-dialog");
      await dialog.getByRole("textbox", { name: "Name" }).fill("checkout-web");
      await record(page, () => press(dialog, "Continue"));
      const ride = await footDuring(page, dialog, () => press(dialog, "Create key"));
      expect(ride.frames).toBeGreaterThan(3);
      expect(ride.apart).toBeLessThanOrEqual(1);
    });

    test("a dialog's footer stands on its edge in every frame while the dialog grows around revealed fields", async ({ page }) => {
      const dialog = await openExample(page, "changing");
      const ride = await footDuring(page, dialog, () => dialog.getByRole("checkbox", { name: "Add them to projects now" }).click());
      expect(ride.frames).toBeGreaterThan(3);
      expect(ride.apart).toBeLessThanOrEqual(1);
    });

    test("Continue focused and clicked while the dialog still grows into a taller step stays put and moves on", async ({ page }) => {
      const dialog = await openExample(page, "step-heights", "step-dialog");
      const focused = await dialog.evaluate(async (box) => {
        const button = () => [...box.querySelectorAll<HTMLElement>("[data-dialog-footer] button")].find((b) => b.innerText.trim() === "Continue")!;
        button().click();
        await new Promise((resolve) => requestAnimationFrame(resolve));
        const next = button();
        const before = next.getBoundingClientRect().y;
        next.focus();
        return { resizing: box.hasAttribute("data-resizing"), scrolled: box.scrollTop, moved: next.getBoundingClientRect().y - before };
      });
      expect(focused).toEqual({ resizing: true, scrolled: 0, moved: 0 });
      await press(dialog, "Continue");
      await expect(dialog.getByRole("heading", { name: "Which models does it cover?" })).toBeVisible();
    });

    test("Done pressed while the dialog still grows stands still under the press and closes the dialog", async ({ page }) => {
      const dialog = await openExample(page, "result", "step-dialog");
      await dialog.getByRole("textbox", { name: "Name" }).fill("checkout-web");
      await record(page, () => press(dialog, "Continue"));
      // Slow enough that the pointer meets the button on its way, however busy the machine is; after the press, or the step's
      // own arrival would begin again and its button wait for it.
      const point = await dialog.evaluate(async (box) => {
        const button = (name: string) => [...box.querySelectorAll<HTMLElement>("[data-dialog-footer] button")].find((b) => b.innerText.trim() === name);
        button("Create key")?.click();
        document.documentElement.style.setProperty("--k-duration-dialog", "14s");
        for (;;) {
          await new Promise((resolve) => requestAnimationFrame(resolve));
          const done = button("Done");
          const r = done?.getBoundingClientRect();
          const at = r && { x: r.x + r.width / 2, y: r.y + r.height / 2 };
          if (done && at && done.contains(document.elementFromPoint(at.x, at.y))) return box.hasAttribute("data-resizing") ? at : null;
        }
      });
      expect(point, "Done could be pressed only after the dialog had stopped growing").not.toBeNull();
      const at = () =>
        dialog.getByRole("button", { name: "Done" }).evaluate((b) => {
          // Its middle: pressed, it gets a little smaller around that.
          const { x, y, width, height } = b.getBoundingClientRect();
          return { x: x + width / 2, y: y + height / 2 };
        });
      await page.mouse.move(point!.x, point!.y);
      await page.mouse.down();
      const pressed = await at();
      await page.evaluate(async () => {
        for (let i = 0; i < 12; i++) await new Promise((resolve) => requestAnimationFrame(resolve));
      });
      const held = await at();
      expect(Math.hypot(held.x - pressed.x, held.y - pressed.y), "it doesn't slide away from under the press").toBeLessThan(1);
      await expect(dialog).toHaveAttribute("data-resizing");
      await page.mouse.up();
      await expect(page.locator("[role=dialog][data-open]")).toHaveCount(0);
    });
  });
}

test("the command palette stands in the middle of the window and doesn't move while someone types", async ({ page }) => {
  await open(page, "/components/command-palette/examples");
  const trigger = page.locator("#ex-basic .pv-stage button").first();
  await trigger.scrollIntoViewIfNeeded();
  await hydrated(page);
  await trigger.click();
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await expect(palette).toBeVisible();
  await atRest(page);
  const box = async () => (await palette.boundingBox()) ?? { x: 0, y: 0, width: 0, height: 0 };
  const before = await box();
  const window = page.viewportSize() ?? { width: 0, height: 0 };
  expect(Math.abs(before.x * 2 + before.width - window.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(before.y * 2 + before.height - window.height)).toBeLessThanOrEqual(1);
  const search = palette.getByRole("combobox");
  for (const typed of ["l", "log", "logging", "zzz", ""]) {
    await search.fill(typed);
    expect(await box()).toEqual(before);
  }
  await page.setViewportSize({ width: window.width, height: 420 });
  const low = await box();
  expect(low.y).toBeGreaterThanOrEqual(24);
  expect(low.y + low.height).toBeLessThanOrEqual(396);
});

test("a mouse that rests over the command palette doesn't take the choice from the keyboard", async ({ page }) => {
  await open(page, "/components/command-palette/examples");
  const trigger = page.locator("#ex-basic .pv-stage button").first();
  await trigger.scrollIntoViewIfNeeded();
  await hydrated(page);
  await trigger.click();
  const palette = page.getByRole("dialog", { name: "Command palette" });
  await palette.getByRole("combobox").fill("l");
  await atRest(page);
  await palette.getByRole("option").nth(3).hover();
  const chosen = palette.locator("[role=option][aria-selected=true]");
  await expect(chosen).toHaveId((await palette.getByRole("option").nth(3).getAttribute("id")) ?? "");
  for (let i = 0; i < 12; i++) await page.keyboard.press("ArrowDown");
  const id = await chosen.getAttribute("id");
  // Longer than a browser takes to say that the mouse is over another row now.
  await page.waitForTimeout(300);
  await expect(chosen).toHaveId(id ?? "");
});

test("a step left while its select is still closing comes back with the choice, in its place and without a browser error", async ({ page }) => {
  const dialog = await openExample(page, "result", "step-dialog");
  await dialog.getByRole("textbox", { name: "Name" }).fill("checkout-web");
  await press(dialog, "Continue");
  const expires = dialog.getByRole("combobox", { name: "Expires" });
  for (const choice of ["Never", "In 30 days", "In 90 days", "Never"]) {
    await expires.click();
    await page.getByRole("option", { name: choice }).click();
    await press(dialog, "Back");
    await press(dialog, "Continue");
    await expect(expires).toHaveText(choice);
  }
  await atRest(page);
  await anchoredAtNaturalSize(page, dialog);
});

test.describe("with reduced motion", () => {
  test.use({ reducedMotion: "reduce" });
  test("a step dialog takes the new step's height and its place at once", async ({ page }) => {
    const dialog = await openExample(page, "step-heights", "step-dialog");
    const samples = await record(page, () => press(dialog, "Continue"));
    expect(Math.abs(samples.at(-1)!.cy)).toBeLessThanOrEqual(1);
    expect(new Set(samples.map((s) => `${Math.round(s.h)} ${Math.round(s.top)}`)).size).toBeLessThanOrEqual(2);
    await anchoredAtNaturalSize(page, dialog);
  });
});

for (const { place, example, filter } of [
  { place: "above", example: "row", filter: "berlin" },
  { place: "below", example: "member", filter: "ada" },
] as const) {
  test(`an anchored list that shrinks while it filters stays against its field ${place} it`, async ({ page }) => {
    await open(page, "/components/combobox/examples");
    const field = page.locator(`#ex-${example} .pv-stage`).getByRole("combobox");
    await field.scrollIntoViewIfNeeded();
    await hydrated(page);
    const box = (await field.boundingBox())!;
    if (place === "above") await page.setViewportSize({ width: 1440, height: Math.round(box.y + box.height + 48) });
    await field.click();
    await field.fill("");
    const list = page.getByRole("listbox");
    await expect(list).toBeVisible();
    await atRest(page);
    const measure = () =>
      list.evaluate((el, example) => {
        const popup = el.closest<HTMLElement>("[data-side]")!;
        const input = document.querySelector<HTMLElement>(`#ex-${example} .pv-stage [role=combobox]`)!.getBoundingClientRect();
        const r = popup.getBoundingClientRect();
        return { side: popup.dataset.side, gap: popup.dataset.side === "top" ? input.top - r.bottom : r.top - input.bottom, height: r.height };
      }, example);
    const before = await measure();
    expect(before.side).toBe(place === "above" ? "top" : "bottom");
    await field.pressSequentially(filter);
    await atRest(page);
    const after = await measure();
    expect(after.side).toBe(before.side);
    expect(after.height).toBeLessThan(before.height - 20);
    expect(Math.abs(after.gap - before.gap)).toBeLessThanOrEqual(1);
  });
}
