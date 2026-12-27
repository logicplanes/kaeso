import { expect, test, type Locator, type Page } from "@playwright/test";
import { stands } from "../../../packages/ui/test/stands";
import { open } from "./support";

const look = (el: Locator) =>
  el.evaluate((node) => {
    const s = getComputedStyle(node);
    return { fill: s.backgroundColor, ring: s.boxShadow };
  });
const lightness = (rgb: string) => {
  const [r = 0, g = 0, b = 0] = (rgb.match(/[\d.]+/g) ?? []).map(Number);
  return r + g + b;
};

// A transition only shows up in getAnimations() once the style change has been applied a frame later.
const settled = (el: Locator) =>
  el.evaluate(async (node) => {
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    await Promise.all(node.getAnimations().map((a) => a.finished));
  });

async function pointAt(page: Page, el: Locator) {
  await el.scrollIntoViewIfNeeded();
  const box = await el.boundingBox();
  if (!box) throw new Error("not on screen");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
}

test("an on switch darkens under the pointer and keeps its fill without the off switch's ring", async ({ page }) => {
  await open(page, "/components/switch/examples");
  const on = page.getByRole("switch", { checked: true }).first();
  const rest = await look(on);
  await pointAt(page, on);
  await expect.poll(async () => (await look(on)).fill).not.toBe(rest.fill);
  expect((await look(on)).ring).toBe("none");
});

test("an on switch's thumb stays at the end of its track under the pointer, in every size and right to left", async ({ page }) => {
  await open(page, "/components/switch/states");
  const gaps = (el: Locator) =>
    el.evaluate((node) => {
      const track = node.getBoundingClientRect();
      const thumb = (node.firstElementChild as HTMLElement).getBoundingClientRect();
      return { start: Math.round(thumb.left - track.left), end: Math.round(track.right - thumb.right) };
    });
  for (const name of ["Small", "Medium", "Large"]) {
    const on = page.getByRole("switch", { name, checked: true, exact: true }).first();
    await pointAt(page, on);
    await settled(on.locator(":scope > *"));
    expect(await on.locator(":scope > *").evaluate((thumb) => thumb.getAnimations().length)).toBe(0);
    expect((await gaps(on)).end).toBe(3);
  }
  await page.evaluate(() => (document.documentElement.dir = "rtl"));
  for (const name of ["Small", "Medium", "Large"]) {
    expect((await gaps(page.getByRole("switch", { name, checked: true, exact: true }).first())).start).toBe(3);
  }
});

test("an invalid field keeps its red ring under the pointer", async ({ page }) => {
  await open(page, "/components/input/examples");
  const field = page.locator(".material-field:has([aria-invalid=true])").first();
  const rest = await look(field);
  await pointAt(page, field);
  await settled(field);
  expect(rest.ring).toContain("rgb(239, 68, 68)");
  expect((await look(field)).ring).toBe(rest.ring);
});

test("a select opened by a click shows its open ring at once and keeps it when the pointer moves into the list", async ({ page }) => {
  await open(page, "/components/select/examples");
  const trigger = page.getByRole("combobox").first();
  await trigger.click();
  await stands(page.getByRole("listbox"));
  await settled(trigger);
  const open_ = await look(trigger);
  expect(open_.ring).toContain("0px 0px 0px 1.5px");
  await pointAt(page, page.getByRole("option").nth(1));
  await settled(trigger);
  expect(await look(trigger)).toEqual(open_);
});

test("a menu button keeps its open fill when the pointer moves from it into the menu", async ({ page }) => {
  await open(page, "/components/menu/examples");
  const trigger = page.getByRole("button", { name: "Actions for checkout-web" });
  await pointAt(page, trigger);
  await settled(trigger);
  const hovered = await look(trigger);
  await trigger.click();
  const menu = page.locator("[data-side][role=menu]");
  await stands(menu);
  await settled(trigger);
  const open_ = await look(trigger);
  expect(open_.fill).not.toBe(hovered.fill);
  await pointAt(page, menu.getByRole("menuitem").first());
  await settled(trigger);
  expect(await look(trigger)).toEqual(open_);
});

test("an icon button reached with Tab shows its tooltip and keeps its own fill", async ({ page }) => {
  await open(page, "/components/button/examples");
  const more = page.getByRole("button", { name: "More actions" }).first();
  const rest = await look(more);
  await more.evaluate((el) => {
    const stops = [...document.querySelectorAll<HTMLElement>("button:not(:disabled), a[href], input:not(:disabled)")];
    stops[stops.indexOf(el as HTMLElement) - 1]?.focus();
  });
  await page.keyboard.press("Tab");
  await expect(more).toBeFocused();
  await expect(page.getByRole("tooltip", { name: "More actions" })).toBeVisible();
  await expect(more).not.toHaveAttribute("data-popup-open");
  expect((await look(more)).fill).toBe(rest.fill);
});

test("a pressed toggle darkens under the pointer instead of turning lighter", async ({ page }) => {
  await open(page, "/components/sidebar/examples");
  const pressed = page.getByRole("button", { name: "Icons only", pressed: true }).first();
  await pressed.scrollIntoViewIfNeeded();
  const rest = await look(pressed);
  await pointAt(page, pressed);
  await expect.poll(async () => (await look(pressed)).fill).not.toBe(rest.fill);
  expect(lightness((await look(pressed)).fill)).toBeLessThan(lightness(rest.fill));
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test("a calendar day takes no hover fill, so a tap never leaves one behind", async ({ page }) => {
    await open(page, "/components/date-picker/examples");
    await page.getByRole("button", { description: "Days", exact: true }).first().tap();
    const calendar = page.getByRole("dialog", { name: "Choose a date range" });
    await stands(calendar);
    const day = calendar
      .locator("td.k-day:not(.k-selected, .k-range-start, .k-range-end, .k-range-middle, .k-disabled, .k-outside, .k-today) > button")
      .first();
    const rest = await look(day);
    await day.evaluate((node) => node.setAttribute("data-probe", ""));
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("DOM.enable");
    await cdp.send("CSS.enable");
    const { root } = await cdp.send("DOM.getDocument", { depth: 0 });
    const { nodeId } = await cdp.send("DOM.querySelector", { nodeId: root.nodeId, selector: "[data-probe]" });
    await cdp.send("CSS.forcePseudoState", { nodeId, forcedPseudoClasses: ["hover"] });
    await settled(day);
    expect((await look(day)).fill).toBe(rest.fill);
  });
});
