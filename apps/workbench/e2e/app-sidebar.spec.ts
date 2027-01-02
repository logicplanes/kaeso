import { expect, test, type Locator, type Page } from "@playwright/test";
import { open } from "./support";

const fill = (el: Locator) => el.evaluate((node) => getComputedStyle(node).backgroundColor);
const example = async (page: Page) => {
  await open(page, "/components/app-sidebar/examples");
  return page.getByRole("navigation", { name: "Console" }).first();
};

for (const colorScheme of ["light", "dark"] as const)
  test(`the area whose pages show is marked, and the one the page is in more, in ${colorScheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme });
    const nav = await example(page);
    const [home, project, settings] = ["Home", "Project", "Settings: a new version is ready"].map((name) => nav.getByRole("link", { name, exact: true })) as [
      Locator,
      Locator,
      Locator,
    ];
    const quiet = await fill(settings);
    await home.hover();
    await expect(nav.getByRole("link", { name: "Support triage" })).toBeVisible();
    await expect.poll(() => fill(home)).not.toBe(quiet);
    const [shown, chosen] = [await fill(home), await fill(project)];
    expect(shown).not.toBe(await fill(nav));
    expect(chosen).not.toBe(shown);
  });

test("a row's menu button goes with the pointer after a click, comes with the keyboard, and stays while its menu is open", async ({ page }) => {
  const nav = await example(page);
  const row = nav.getByRole("link", { name: "checkout-web" });
  const more = nav.getByRole("button", { name: "More for checkout-web" });
  await row.click();
  await expect(more).toHaveCSS("opacity", "1");
  await page.mouse.move(0, 0);
  await expect(more).toHaveCSS("opacity", "0");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowDown");
  await expect(row).toBeFocused();
  await expect(more).toHaveCSS("opacity", "1");
  await more.click();
  await page.getByRole("menuitem", { name: "Copy link" }).hover();
  await expect(more).toHaveCSS("opacity", "1");
  await expect(row).toHaveCSS("padding-right", "32px");
  expect(await fill(row)).not.toBe("rgba(0, 0, 0, 0)");
});

test("with forced colours the area the page is in has its outline, and what waits keeps its dot", async ({ page }) => {
  await page.emulateMedia({ forcedColors: "active" });
  const nav = await example(page);
  await expect(nav.getByRole("link", { name: "Project", exact: true })).toHaveCSS("outline-style", "solid");
  await expect(nav.getByRole("link", { name: "Home" })).toHaveCSS("outline-style", "none");
  const dot = nav.getByRole("link", { name: /^Settings/ }).locator("span[aria-hidden]");
  expect(await fill(dot)).not.toBe(await fill(nav));
});
