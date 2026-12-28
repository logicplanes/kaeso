import { expect, test, type Locator } from "@playwright/test";
import { open } from "./support";

/** A filter chip draws its ring over its segments. */
const ring = (el: Locator) => el.evaluate((node) => getComputedStyle(node, node.classList.contains("ring-over") ? "::after" : null).boxShadow);
const top = async (el: Locator) => (await el.boundingBox())?.y ?? Number.NaN;

test("the select, the filter and the field of a bar carry one ring", async ({ page }) => {
  await open(page, "/components/toolbar/states");
  for (const theme of ["Light", "Dark"]) {
    const bar = page
      .getByRole("region", { name: theme })
      .getByRole("toolbar")
      .filter({ has: page.getByRole("combobox", { name: "Time range" }) });
    const select = await ring(bar.getByRole("combobox", { name: "Time range" }));
    expect(select).toContain("inset");
    expect(await ring(bar.getByRole("group", { name: "Filter: Status" })), theme).toBe(select);
    expect(await ring(bar.locator(".material-field")), theme).toBe(select);
  }
});

test("in a narrow bar the filters take a second line and the end keeps its place on the first", async ({ page }) => {
  await open(page, "/components/toolbar/states");
  const bar = page.getByRole("region", { name: "Light" }).getByRole("toolbar", { name: "Filter requests" }).nth(1);
  const end = bar.getByRole("button", { name: "Display options" });
  const first = bar.getByRole("group", { name: "Filter: Status" });
  expect(await top(end)).toBe(await top(first));
  expect(await top(bar.getByRole("button", { name: "Add filter" }))).toBeGreaterThan(await top(first));
  const [barBox, endBox] = [await bar.boundingBox(), await end.boundingBox()];
  expect(endBox!.x + endBox!.width).toBeCloseTo(barBox!.x + barBox!.width, 0);
});

test("Tab leads from a filled search on to the bar's other controls", async ({ page }) => {
  await open(page, "/components/toolbar/states");
  const search = page.getByRole("searchbox", { name: "Search projects" }).last();
  await search.click();
  await expect(search).toHaveValue("billing");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Clear search" }).last()).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("combobox", { name: "Sort" }).last()).toBeFocused();
});
