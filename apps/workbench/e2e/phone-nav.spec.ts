import { expect, test, type Locator, type Page } from "@playwright/test";
import { open } from "./support";

const fill = (el: Locator) => el.evaluate((node) => getComputedStyle(node).backgroundColor);
const example = async (page: Page) => {
  await open(page, "/components/phone-nav/examples");
  return page.getByRole("navigation", { name: "Console" }).first();
};

for (const colorScheme of ["light", "dark"] as const)
  test(`only the page one is on has a fill, in ${colorScheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    const nav = await example(page);
    const none = "rgba(0, 0, 0, 0)";
    expect(await fill(nav.getByRole("button", { name: "Analytics" }))).toBe(none);
    expect(await fill(nav.getByRole("button", { name: "Request logs" }))).not.toBe(none);
  });

test("with forced colours what waits keeps its dots, and the search has an edge that grows with the focus", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  const nav = await example(page);
  const ground = await fill(nav);
  for (const name of [/^Limits:/, /^Settings:/])
    expect(await fill(nav.getByRole("button", { name }).locator("span[aria-hidden].rounded-pill"))).not.toBe(ground);
  const box = nav.getByRole("searchbox").locator("..");
  await expect(box).toHaveCSS("outline-width", "1px");
  await nav.getByRole("searchbox").click();
  await expect(box).toHaveCSS("outline-width", "2px");
});

test("the search shows that it takes typing, here and in a sidebar", async ({ page }) => {
  const rings = async (field: Locator) => {
    const ring = () => field.locator("..").evaluate((el) => getComputedStyle(el).boxShadow);
    const rest = await ring();
    await field.click();
    await expect.poll(ring).not.toBe(rest);
  };
  await rings((await example(page)).getByRole("searchbox"));
  await open(page, "/components/app-sidebar/examples");
  const nav = page.getByRole("navigation", { name: "Console" }).first();
  await nav.getByRole("link", { name: /^Settings:/ }).click();
  await rings(nav.getByRole("searchbox", { name: "Search settings" }));
});

test("the other organizations are one press from the heading of this one's settings", async ({ page }) => {
  const nav = await example(page);
  await nav.getByRole("button", { name: /^Settings:/ }).click();
  await nav.getByRole("group", { name: "Northwind Labs" }).getByRole("button", { name: "Switch organization" }).click();
  await expect(nav.getByRole("group", { name: "Organizations" }).getByRole("button", { name: "Northwind Labs" })).toHaveAttribute("aria-current", "page");
});
