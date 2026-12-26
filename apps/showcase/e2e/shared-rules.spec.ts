import { expect, test, type Locator, type Page } from "@playwright/test";
import { open } from "./support";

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
  await open(page, "/components/filter-row/examples");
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
  const off = page.getByRole("combobox", { name: "Budget alerts" }).first();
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
