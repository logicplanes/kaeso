import { expect, test, type Locator } from "@playwright/test";
import { open } from "./support";

const PAGE = "/components/settings-group/states";
const box = async (l: Locator) => (await l.boundingBox())!;

test("lists to choose from stand under each other in one width, whatever is chosen", async ({ page }) => {
  await open(page, PAGE);
  const [currency, zone] = await Promise.all(["Currency", "Time zone for limits"].map((name) => box(page.getByRole("combobox", { name }).first())));
  expect(currency!.width).toBe(zone!.width);
  expect(currency!.x).toBe(zone!.x);
  const [alerts, reached] = await Promise.all(["Budget alerts", "Limit reached"].map((name) => box(page.getByRole("combobox", { name }).first())));
  expect(alerts!.width).toBe(reached!.width);
  expect(alerts!.width).toBeLessThan(currency!.width);
});

test("a list that looks like text is as wide as its word and ends on the row's edge", async ({ page }) => {
  await open(page, PAGE);
  const model = page.getByRole("combobox", { name: "Model" }).first();
  const row = model.locator("xpath=ancestor::*[@data-framed]/*[1]");
  const { width, edge } = await model.evaluate((el) => ({
    width: el.getBoundingClientRect().width,
    edge: el.getBoundingClientRect().right - parseFloat(getComputedStyle(el).paddingRight),
  }));
  expect(width).toBeLessThan(200);
  expect(edge).toBeCloseTo((await box(row)).x + (await box(row)).width - 20, 0);
});

test("in a narrow row a field fills a line of its own, a value stays at the end", async ({ page }) => {
  await open(page, PAGE);
  const narrow = page
    .locator("[data-framed]")
    .filter({ has: page.getByRole("button", { name: "Change email" }) })
    .first();
  const group = await box(narrow);
  const currency = await box(narrow.getByRole("combobox", { name: "Currency" }));
  expect(currency.x).toBeCloseTo(group.x + 20, 0);
  expect(currency.width).toBeCloseTo(group.width - 40, 0);
  const created = await box(narrow.getByText("19 Jul 2026"));
  expect(created.x + created.width).toBeCloseTo(group.x + group.width - 20, 0);
  expect(Math.abs(created.y - (await box(narrow.getByText("Created"))).y)).toBeLessThan(2);
});

test("rows stay apart from each other where the system draws its own colours", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  await open(page, PAGE);
  const rows = page.getByRole("group", { name: "Content logging" }).first().locator("> *");
  expect(await rows.evaluateAll((all) => all.map((row) => getComputedStyle(row).borderTopWidth))).toEqual(["0px", "1px"]);
});

test("a time zone in a settings row is found by its place, ends its list on the row's edge and keeps the focus while it is saved", async ({ page }) => {
  await open(page, "/components/settings-group/examples");
  const zone = page.getByRole("combobox", { name: "Time zone of the reports" });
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
