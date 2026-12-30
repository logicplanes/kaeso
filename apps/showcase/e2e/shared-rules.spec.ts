import { expect, test, type Locator, type Page } from "@playwright/test";
import { open } from "./support";
import { stands } from "../../../packages/ui/test/stands";

/** What a colour variable is where the element stands, as the browser writes it. */
const colour = (el: Locator, name: string) =>
  el.evaluate((node, variable) => {
    const probe = document.createElement("i");
    probe.style.color = `var(${variable})`;
    node.append(probe);
    const value = getComputedStyle(probe).color;
    probe.remove();
    return value;
  }, name);
const ring = (el: Locator) => el.evaluate((node) => getComputedStyle(node).boxShadow);
const fill = (el: Locator) => el.evaluate((node) => getComputedStyle(node).backgroundColor);
const right = async (el: Locator) => {
  const box = await el.boundingBox();
  if (!box) throw new Error("not on screen");
  return box.x + box.width;
};

const inBar = async (page: Page) => {
  await open(page, "/components/toolbar");
  return page.getByRole("toolbar").getByRole("combobox").first();
};

test("a field in a bar carries a button's ring, one in a form a field's", async ({ page }) => {
  const bar = await inBar(page);
  expect(await ring(bar)).toContain(await colour(bar, "--k-line-strong"));
  await open(page, "/components/select/examples");
  const form = page.locator("[data-examples-page]").getByRole("combobox").first();
  expect(await ring(form)).toContain(await colour(form, "--k-line-field"));
});

test("with more contrast asked for, a field in a bar keeps the strong ring", async ({ page }) => {
  await page.emulateMedia({ contrast: "more" });
  const bar = await inBar(page);
  expect(await ring(bar)).toContain(await colour(bar, "--k-line-field"));
});

test("on a phone a bar's fields carry a soft fill in place of a ring", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const bar = await inBar(page);
  expect(await ring(bar)).toBe("none");
  expect(await fill(bar)).toBe(await colour(bar, "--k-fill-1"));
});

test("in dark a disabled control on a card stands out from it as on the page", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await open(page, "/components/settings-group/states");
  const off = page.locator(`[data-states-theme="dark"]`).getByRole("combobox", { name: "Sent when" }).first();
  expect(await fill(off)).toBe(await colour(off, "--k-fill-2"));
  expect(await fill(off)).not.toBe(await colour(off, "--k-bg-raised"));
});

test("a quiet button at the end of a heading's line ends on the content's edge with its word", async ({ page }) => {
  await open(page, "/components/section/states");
  const edit = page.getByRole("button", { name: "Edit", exact: true }).first();
  const header = page.locator("header").filter({ has: edit }).first();
  const padding = await edit.evaluate((node) => parseFloat(getComputedStyle(node).paddingRight));
  expect((await right(edit)) - padding).toBeCloseTo(await right(header), 0);
  const invite = page.getByRole("button", { name: "Invite member" }).first();
  expect(await right(invite), "a button with an edge of its own stays inside").toBeCloseTo(await right(page.locator("header").filter({ has: invite }).first()), 0);
});

test("a section's heading stands as far from its content beside a button as without one", async ({ page }) => {
  await open(page, "/components/section/states");
  const room = (name: string) =>
    page
      .getByRole("heading", { name, exact: true })
      .first()
      .evaluate((title) => {
        const header = title.closest("header")!;
        const top = title.getBoundingClientRect();
        return [top.top - header.getBoundingClientRect().top, header.nextElementSibling!.getBoundingClientRect().top - top.bottom];
      });
  const alone = await room("No outer spacing");
  expect(await room("Allowed networks")).toEqual(alone);
  expect(await room("Models")).toEqual(alone);
});

for (const [where, width] of [
  ["a computer", 1440],
  ["a phone", 390],
] as const)
  test(`on ${where} a section's action stands in the middle of the title and its description`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await open(page, "/components/section/examples");
    const action = page.getByRole("button", { name: "Invite", exact: true }).first();
    const off = await action.evaluate((button) => {
      const middle = (box: DOMRect) => (box.top + box.bottom) / 2;
      const text = button.closest("header")!.firstElementChild!;
      return { lines: text.children.length, by: middle(button.getBoundingClientRect()) - middle(text.getBoundingClientRect()) };
    });
    expect(off.lines, "a title and its description").toBe(2);
    expect(Math.abs(off.by)).toBeLessThanOrEqual(1);
  });

test("on a phone a short action stays beside a long heading", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, "/components/section/examples");
  const action = page.getByRole("button", { name: "Invite", exact: true }).first();
  const [button, text] = await action.evaluate((node) => [node, node.closest("header")!.firstElementChild!].map((each) => each.getBoundingClientRect().toJSON() as DOMRect));
  expect(button!.left, "beside the words").toBeGreaterThanOrEqual(text!.right);
  expect(button!.top, "within their height, not under them").toBeGreaterThanOrEqual(text!.top);
  expect(button!.bottom).toBeLessThanOrEqual(text!.bottom);
});

test("a phone's soft fill wins over the quiet ring on one element, and a light region on a dark card has its own switched-off fill", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await open(page, "/components/toolbar/examples");
  const read = () =>
    page.evaluate(() => {
      const of = (cls: string, name: string) => {
        const el = document.createElement("div");
        el.className = cls;
        document.body.append(el);
        const value = getComputedStyle(el).getPropertyValue(name).trim();
        el.remove();
        return value;
      };
      const card = document.createElement("div");
      card.className = "bg-raised";
      card.innerHTML = '<div data-theme="light"></div>';
      document.body.append(card);
      const light = getComputedStyle(card.firstElementChild!).getPropertyValue("--k-fill-disabled").trim();
      card.remove();
      return { bar: of("rings-quiet phone-controls-soft", "--k-shadow-field"), light };
    });
  expect(await read()).toEqual({ bar: expect.stringContaining("inset"), light: "" });
  await page.setViewportSize({ width: 390, height: 844 });
  expect((await read()).bar).toBe("none");
});

test("an empty state's words break inside their room, and a list in a card says it in one row", async ({ page }) => {
  await open(page, "/components/empty/states");
  const light = page.getByRole("region", { name: "Light" });
  const long = light.getByRole("heading", { name: /europe-west/ });
  const [words, room] = await Promise.all([long.boundingBox(), long.locator("xpath=ancestor::*[contains(@class, 'w-320')]").boundingBox()]);
  expect(words!.x).toBeGreaterThanOrEqual(room!.x);
  expect(words!.x + words!.width).toBeLessThanOrEqual(room!.x + room!.width);
  const card = light.getByRole("grid", { name: "Webhooks" });
  expect((await card.boundingBox())!.height).toBeLessThan(72);
  await expect(card).toContainText("No webhooks yet");
});

test("on paper a page is light and whole, whatever theme is chosen", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await open(page, "/components/checkbox");
  await page.evaluate(() => (document.documentElement.dataset.theme = "dark"));
  const text = () => page.getByRole("heading", { level: 1 }).evaluate((el) => getComputedStyle(el).color);
  const onScreen = await text();
  await page.emulateMedia({ media: "print", colorScheme: "dark" });
  const onPaper = await text();
  expect(onPaper).not.toBe(onScreen);
  await page.emulateMedia({ media: "screen", colorScheme: "light" });
  await page.evaluate(() => delete document.documentElement.dataset.theme);
  expect(await text()).toBe(onPaper);

  await page.emulateMedia({ media: "print" });
  await expect(page.getByRole("button", { name: "Copy page" })).toBeHidden();
  await expect(page.getByRole("navigation", { name: "On this page" })).toHaveCount(0);
  // Nothing scrolls in a box of its own, where paper would show the first screen only.
  expect(await page.locator("#k-panel").evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
  expect(await page.evaluate(() => document.documentElement.scrollHeight > 2 * innerHeight)).toBe(true);
  const box = page.getByRole("checkbox", { checked: true }).first().locator(".choice-mark");
  expect(await box.evaluate((el) => getComputedStyle(el).getPropertyValue("print-color-adjust"))).toBe("exact");
});

test("a sheet that is a part of the page leaves the page on paper", async ({ page }) => {
  await open(page, "/components/sheet");
  await page.getByRole("button", { name: "Open request" }).click();
  await stands(page.getByRole("dialog", { name: "POST /v1/messages" }));
  await page.emulateMedia({ media: "print" });
  await expect(page.locator("#k-panel")).toBeVisible();
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
});
