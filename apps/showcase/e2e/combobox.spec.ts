import { expect, test, type Locator } from "@playwright/test";
import { open } from "./support";

const marked = (field: Locator) => field.evaluate((el: HTMLInputElement) => el.value.slice(el.selectionStart ?? 0, el.selectionEnd ?? 0));

test("a press on a chosen name marks it, a second one puts the cursor there, and what is typed takes its place", async ({ page }) => {
  await open(page, "/components/combobox");
  const member = page.locator("#ex-member, [data-preview]").getByRole("combobox", { name: "Member" }).first();
  await member.click({ position: { x: 20, y: 10 } });
  await expect(page.getByRole("listbox")).toBeVisible();
  expect(await marked(member)).toBe("Lin Park");
  await member.click({ position: { x: 20, y: 10 } });
  expect(await marked(member)).toBe("");
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("tomas@");
  await expect(page.getByRole("option")).toHaveCount(1);
  await page.keyboard.press("Enter");
  await expect(member).toHaveValue("Tomás Ruiz");
  await page.keyboard.type("mira");
  await expect(member).toHaveValue("mira");
  await page.keyboard.press("Escape");
  await expect(member).toHaveValue("Tomás Ruiz");
});

test("a time zone in a settings row is found by its place, ends its list on the row's edge and keeps the focus while it is saved", async ({ page }) => {
  await open(page, "/components/combobox");
  const zone = page.getByRole("combobox", { name: "Time zone for limits" });
  await zone.click();
  const list = page.getByRole("listbox");
  await expect(list).toBeVisible();
  const right = (el: Element) => Math.round(el.getBoundingClientRect().right);
  const popup = await list.evaluate((el) => Math.round(el.closest("[data-align]")!.getBoundingClientRect().right));
  expect(Math.abs(popup - (await zone.locator("xpath=..").evaluate(right)))).toBeLessThanOrEqual(1);
  await page.keyboard.type("new york");
  await page.keyboard.press("Enter");
  await expect(zone).toHaveAttribute("aria-busy", "true");
  await expect(zone).toHaveValue("America/New_York");
  await expect(zone).toBeFocused();
  await expect(zone).not.toHaveAttribute("aria-busy");
  await expect(zone).toBeFocused();
});

test("a chip reached with the arrow keys shows the keyboard's ring, and its name and cross stand on one line", async ({ page }) => {
  await open(page, "/components/combobox");
  const models = page.getByRole("combobox", { name: "Models" }).first();
  await models.focus();
  await page.keyboard.press("ArrowLeft");
  const chip = page.getByLabel("claude-haiku-4-5", { exact: true }).first();
  await expect(chip).toBeFocused();
  await expect(chip).toHaveCSS("outline-style", "solid");
  const middle = (el: Element) => {
    const { top, height } = el.getBoundingClientRect();
    return top + height / 2;
  };
  expect(Math.abs((await chip.locator("span").first().evaluate(middle)) - (await chip.getByRole("button").evaluate(middle)))).toBeLessThanOrEqual(0.5);
  await page.keyboard.press("Backspace");
  await expect(chip).toHaveCount(0);
});

test("a name that is cut off is said whole on hover", async ({ page }) => {
  await open(page, "/components/combobox/states");
  const project = page.getByRole("combobox", { name: "Project", exact: true }).first();
  await project.hover();
  await expect(page.getByRole("tooltip")).toHaveText("A project whose name is much longer than any column has room for");
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  test("the field and its arrow take a finger, and the arrow brings up no keyboard", async ({ page }) => {
    await open(page, "/components/combobox");
    const zone = page.getByRole("combobox", { name: "Time zone for limits" });
    await zone.scrollIntoViewIfNeeded();
    const arrow = zone.locator("xpath=..").getByRole("button", { name: "Show options" });
    const reach = await arrow.evaluate((el) => {
      const { left, top, width, height } = el.getBoundingClientRect();
      const hits = (x: number, y: number) => el.contains(document.elementFromPoint(x, y));
      const along = (at: (i: number) => boolean) => Array.from({ length: 80 }, (_, i) => i - 40).filter(at).length;
      return [along((i) => hits(left + width / 2 + i, top + height / 2)), along((i) => hits(left + width / 2, top + height / 2 + i))];
    });
    expect(Math.min(...reach)).toBeGreaterThanOrEqual(43);
    await arrow.tap();
    await expect(page.getByRole("listbox")).toBeVisible();
    await expect(zone).not.toBeFocused();
  });
});
