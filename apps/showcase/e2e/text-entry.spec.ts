import { expect, test, type Page } from "@playwright/test";
import { hydrated, open } from "./support";

const pane = (page: Page) => page.locator("[data-preview] .pv-stage").first();

test("a selected ButtonGroup item stands out from its group by at least 3:1 in both themes", async ({ page }) => {
  await open(page, "/components/button-group/states");
  const ratios = await page.evaluate(() => {
    const ctx = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
    if (!ctx) throw new Error("no 2d canvas");
    const rgb = (colour: string) => {
      ctx.clearRect(0, 0, 1, 1);
      ctx.fillStyle = colour;
      ctx.fillRect(0, 0, 1, 1);
      return [...ctx.getImageData(0, 0, 1, 1).data].slice(0, 3);
    };
    const lum = (c: number[]) => {
      const [r = 0, g = 0, b = 0] = c.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    return ["light", "dark"].map((theme) => {
      const cell = document.querySelector(`[data-states-theme="${theme}"] [data-cell="attached-selected"]`);
      const selected = cell?.querySelector("[aria-pressed=true]");
      const group = cell?.querySelector("[role=group]");
      if (!selected || !group) return 0;
      const [a, b] = [lum(rgb(getComputedStyle(selected).backgroundColor)), lum(rgb(getComputedStyle(group).backgroundColor))];
      return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    });
  });
  for (const ratio of ratios) expect(ratio).toBeGreaterThanOrEqual(3);
});

test("OTPInput puts the caret on the clicked cell and fills every cell from a code pasted with a space", async ({ page }) => {
  await open(page, "/components/otp-input");
  const input = pane(page).getByRole("textbox", { name: /code/i });
  await input.focus();
  await page.keyboard.type("418207");
  const third = pane(page).locator(".material-field").nth(2);
  const box = await third.boundingBox();
  if (!box) throw new Error("no cell");
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await expect(third).toHaveAttribute("data-focused", "");
  await page.keyboard.type("5");
  await expect(input).toHaveValue("415207");
  await page.keyboard.press("ArrowLeft");
  await expect(pane(page).locator(".material-field").nth(2)).toHaveAttribute("data-focused", "");
  await input.fill("");
  await page.evaluate(() => {
    const el = document.querySelector<HTMLInputElement>("[data-preview] .pv-stage input[autocomplete=one-time-code]");
    const data = new DataTransfer();
    data.setData("text", "552 019");
    el?.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
  });
  await expect(input).toHaveValue("552019");
});

test("a horizontal Field's label sits on its control's text line at every size", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page, "/components/field/states");
  const offsets = await page.evaluate(() => {
    const section = document.querySelector('[data-states-theme="light"]');
    const middle = (el: Element) => {
      const r = el.getBoundingClientRect();
      return r.top + r.height / 2;
    };
    return ["sm", "md", "lg", "xl"].map((size) => {
      const label = [...(section?.querySelectorAll("label") ?? [])].find((l) => l.textContent === `Name (${size})`);
      const input = label && document.getElementById(label.htmlFor);
      return label && input ? Math.abs(middle(label) - middle(input)) : 99;
    });
  });
  for (const offset of offsets) expect(offset).toBeLessThanOrEqual(2);
});

test("a Fieldset is named by its legend", async ({ page }) => {
  await open(page, "/components/field");
  await expect(page.getByRole("group", { name: "New key" })).toBeVisible();
});

test("a refused form takes the focus to its wrong field, and an error that goes leaves the cursor there", async ({ page }) => {
  await open(page, "/components/field");
  const form = page.locator("form").filter({ has: page.getByRole("button", { name: "Create key" }) });
  const name = form.getByRole("textbox", { name: "Name" });
  await name.scrollIntoViewIfNeeded();
  await hydrated(page);
  await form.getByRole("button", { name: "Create key" }).click();
  await expect(name).toBeFocused();
  await expect(name).toHaveAccessibleDescription("Another key has this name. Choose a different one.");
  await page.keyboard.press("End");
  await page.keyboard.type("-2");
  await expect(name).toBeFocused();
  await expect(name).toHaveValue("checkout-web-2");
  await expect(name).not.toHaveAttribute("aria-invalid", "true");
});

test("a drag that starts beside a field's first letter selects its text", async ({ page }) => {
  await open(page, "/components/input");
  const input = pane(page).getByRole("textbox", { name: "Key name" });
  const box = await pane(page).locator(".material-field").boundingBox();
  if (!box) throw new Error("no field");
  const middle = box.y + box.height / 2;
  await page.mouse.move(box.x + 6, middle);
  await page.mouse.down();
  await page.mouse.move(box.x + 40, middle, { steps: 4 });
  await page.mouse.move(box.x + box.width - 20, middle, { steps: 4 });
  await page.mouse.up();
  expect(await input.evaluate((el: HTMLInputElement) => [el.selectionStart, el.selectionEnd])).toEqual([0, "checkout-web".length]);
});

test("the eye shows a key and leaves the cursor where it was", async ({ page }) => {
  await open(page, "/components/input");
  const input = page.getByRole("textbox", { name: "Provider key" });
  await input.focus();
  await hydrated(page);
  await input.evaluate((el: HTMLInputElement) => el.setSelectionRange(4, 4));
  await page.getByRole("button", { name: "Show key" }).click();
  await expect(input).toHaveAttribute("type", "text");
  await expect(input).toBeFocused();
  expect(await input.evaluate((el: HTMLInputElement) => el.selectionStart)).toBe(4);
});

test("by keyboard, the button at a field's end has the ring to itself, inside the field's edge", async ({ page }) => {
  await open(page, "/components/input/states");
  const input = page.getByRole("textbox", { name: "Provider key" }).first();
  const field = page.locator(".material-field").filter({ has: input }).first();
  const ring = () => field.evaluate((el) => getComputedStyle(el).boxShadow);
  await input.focus();
  await expect.poll(ring).toContain("1.5px");
  await page.keyboard.press("Tab");
  const eye = field.getByRole("button");
  await expect(eye).toBeFocused();
  await expect.poll(ring).not.toContain("1.5px");
  await expect(eye).toHaveCSS("outline-style", "solid");
  await expect(eye).toHaveCSS("outline-offset", "-2px");
});

test("what the browser fills in stands on the field's own ground", async ({ page }) => {
  await open(page, "/components/input");
  const devtools = await page.context().newCDPSession(page);
  await devtools.send("DOM.enable");
  await devtools.send("CSS.enable");
  const { root } = await devtools.send("DOM.getDocument");
  const { nodeId } = await devtools.send("DOM.querySelector", { nodeId: root.nodeId, selector: ".pv-stage input" });
  await devtools.send("CSS.forcePseudoState", { nodeId, forcedPseudoClasses: ["autofill"] });
  const input = pane(page).getByRole("textbox", { name: "Key name" });
  expect(await input.evaluate((el) => el.matches(":autofill"))).toBe(true);
  expect(await input.evaluate((el) => getComputedStyle(el).backgroundClip)).toBe("text");
});

test.describe("under a finger", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test("a field of any size answers 44px, and its prefix is as large as what is typed", async ({ page }) => {
    await open(page, "/components/input/states");
    const field = page.locator(".material-field").filter({ has: page.getByRole("textbox", { name: "Size sm" }) }).first();
    const reach = await field.evaluate((el) => {
      el.scrollIntoView({ block: "center" });
      const box = el.getBoundingClientRect();
      const x = box.left + box.width / 2;
      let hit = 0;
      for (let y = box.top - 12; y < box.bottom + 12; y++) if (el.contains(document.elementFromPoint(x, y))) hit++;
      return { drawn: box.height, hit };
    });
    expect(reach.drawn).toBe(32);
    expect(reach.hit).toBeGreaterThanOrEqual(44);
    const sizes = await field.evaluate((el) => ["span", "input"].map((part) => getComputedStyle(el.querySelector(part)!).fontSize));
    expect(sizes).toEqual(["16px", "16px"]);
  });
});

test("a number reached with Tab is replaced by what one types, although its thousands mark goes", async ({ page }) => {
  await open(page, "/components/number-input");
  const amount = page.getByRole("spinbutton", { name: "Amount" });
  await expect(amount).toHaveValue("1,250.00");
  await amount.focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await expect(amount).toBeFocused();
  await expect(amount).toHaveValue("1250.00");
  await page.keyboard.type("75,5");
  await expect(amount).toHaveValue("75,5");
  await page.keyboard.press("Tab");
  await expect(amount).toHaveValue("75.5");
});

test("a NumberInput's plus goes on while it is held, and the field keeps the cursor", async ({ page }) => {
  await open(page, "/components/number-input");
  const days = pane(page).getByRole("spinbutton");
  const plus = await pane(page).getByRole("button", { name: "Increase" }).boundingBox();
  if (!plus) throw new Error("no plus");
  await page.mouse.move(plus.x + plus.width / 2, plus.y + plus.height / 2);
  await page.mouse.down();
  await expect(days).toHaveValue("91");
  await expect(days).toBeFocused();
  await expect.poll(async () => Number(await days.inputValue())).toBeGreaterThan(94);
  await page.mouse.up();
  const left = await days.inputValue();
  await page.keyboard.press("ArrowDown");
  await expect(days).toHaveValue(String(Number(left) - 1));
});

test("the lines above stay as they are while one types on in a Textarea", async ({ page }) => {
  await open(page, "/components/textarea/states");
  const field = page.getByRole("textbox", { name: "Notes" }).first();
  await field.fill("");
  await field.pressSequentially("Rotate this key every 90 days");
  const box = await field.boundingBox();
  if (!box) throw new Error("no field");
  const firstLine = { x: box.x + 16, y: box.y + 8, width: box.width - 32, height: 20 };
  const before = await page.screenshot({ clip: firstLine });
  await field.pressSequentially(" and");
  expect((await page.screenshot({ clip: firstLine })).equals(before)).toBe(true);
});

test("a Textarea of one line is as high as the Input beside it", async ({ page }) => {
  await open(page, "/components/textarea/states");
  for (const size of ["sm", "md"]) {
    const input = page.getByRole("textbox", { name: `Name, ${size}` }).first();
    const heights = [input, page.getByRole("textbox", { name: `One line, ${size}` }).first()].map((field) =>
      field.evaluate((el) => el.closest(".material-field")?.getBoundingClientRect().height),
    );
    const [one, other] = await Promise.all(heights);
    expect(other, size).toBe(one);
  }
});

test("a tag pressed in a TagInput becomes text in its own place, and goes back there corrected", async ({ page }) => {
  await open(page, "/components/tag-input");
  const field = pane(page).getByRole("textbox", { name: "Email addresses" });
  const wrong = pane(page).getByRole("button", { name: "Change mira@northwind" });
  const before = await wrong.boundingBox();
  await wrong.click();
  await expect(field).toBeFocused();
  await expect(field).toHaveValue("mira@northwind");
  const now = await field.boundingBox();
  if (!before || !now) throw new Error("no field");
  expect(Math.abs(now.y + now.height / 2 - (before.y + before.height / 2))).toBeLessThanOrEqual(1);
  await expect(pane(page).getByText("“mira@northwind” is not an email address.")).toBeVisible();
  await page.keyboard.type(".example,");
  await expect(pane(page).getByRole("button", { name: "Change mira@northwind.example" })).toBeVisible();
  await expect(field).not.toHaveAttribute("aria-invalid", "true");
  const second = pane(page).getByRole("button", { name: "Change tomas@northwind.example" });
  const stood = await second.boundingBox();
  await second.click();
  const stands = await field.boundingBox();
  expect(Math.abs((stands?.x ?? 0) - (stood?.x ?? -9))).toBeLessThanOrEqual(1);
});

test("what is typed in a TagInput has the room it needs, whatever stands beside it", async ({ page }) => {
  await open(page, "/components/tag-input/states");
  const field = page.getByRole("textbox", { name: "Invite members" }).nth(1);
  const height = () => field.evaluate((el) => el.closest(".material-field")?.getBoundingClientRect().height);
  const one = await height();
  expect(one).toBe(36);
  await field.pressSequentially("mira@northwind.example");
  expect(await field.evaluate((el: HTMLInputElement) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
});
