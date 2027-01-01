import { expect, type Locator, type Page } from "@playwright/test";
import { ORIGIN, served, sessionAs, test } from "./answers";

const PROJECTS = "/orgs/org_northwind/projects";
const LIMITS = "/orgs/org_northwind/projects/proj_checkout/limits";
const tooltips = (tab: Page) => tab.locator('[role="tooltip"]');
// One that goes is still there for a moment as the next one comes.
const openTooltip = (tab: Page) => tab.locator('[role="tooltip"][data-open]');
const rail = (tab: Page) => tab.locator("[data-sidebar-rail] button[aria-haspopup=menu]");

const MENUS: { menu: string; path: string; opener: (tab: Page) => Locator; entry: string | RegExp }[] = [
  { menu: "the account's menu", path: PROJECTS, opener: (tab) => rail(tab).last(), entry: "Send feedback" },
  { menu: "the organizations' menu", path: PROJECTS, opener: (tab) => rail(tab).first(), entry: /Northwind Labs/ },
  { menu: "what can be created", path: LIMITS, opener: (tab) => tab.getByRole("button", { name: "Create", exact: true }), entry: /./ },
  { menu: "a row's menu", path: LIMITS, opener: (tab) => tab.getByRole("button", { name: /^Actions for the monthly spend/ }), entry: /./ },
];
const WAYS: Record<string, (tab: Page, opener: Locator, entry: Locator) => Promise<void>> = {
  "an entry pressed with the mouse": async (tab, opener, entry) => {
    await opener.click();
    await entry.click();
  },
  "an entry chosen with Enter": async (tab, opener, entry) => {
    await opener.focus();
    await tab.keyboard.press("Enter");
    await expect(entry).toBeVisible();
    // The focus follows a moment after the menu shows. Keys pressed before that move between the sidebar's buttons.
    await expect(tab.locator('[role^="menuitem"]:focus')).toBeVisible();
    await tab.keyboard.press("ArrowDown");
    await tab.keyboard.press("ArrowUp");
    await tab.keyboard.press("Enter");
  },
  "Escape, the pointer still on what opened it": async (tab, opener, entry) => {
    await opener.click();
    await expect(entry).toBeVisible();
    await tab.keyboard.press("Escape");
  },
};

for (const { menu, path, opener, entry } of MENUS)
  for (const [way, closes] of Object.entries(WAYS))
    test(`${menu}: ${way} brings no tooltip up, and pointing or Tab does as ever`, async ({ browser, answers }) => {
      const context = await browser.newContext();
      const tab = await context.newPage();
      // Safari on a Mac gives a focus no ring that a page could ask about, so there the library has a way of its own.
      await tab.addInitScript(() => Object.defineProperty(navigator, "platform", { get: () => "MacIntel" }));
      await served(tab, answers);
      await sessionAs(tab, answers, () => ({ feedback: true }));
      await tab.goto(ORIGIN + path);
      const button = opener(tab);
      await expect(button).toBeVisible();
      await tab.waitForLoadState("networkidle");
      await closes(tab, button, tab.getByRole("menuitem").or(tab.getByRole("menuitemradio")).filter({ hasText: entry }).first());
      await tab.waitForTimeout(1_500);
      await expect(tooltips(tab)).toHaveCount(0);

      // Where the entry led to another page or opened something, that is where people are now.
      if (new URL(tab.url()).pathname !== path || (await tab.getByRole("dialog").count())) return context.close();
      await expect(button).toBeFocused();
      await tab.mouse.move(700, 500);
      await button.hover();
      await expect(openTooltip(tab)).toBeVisible();
      await tab.mouse.move(700, 500);
      await expect(tooltips(tab)).toHaveCount(0);
      // A row is one stop for Tab, and its button isn't it.
      if (await tab.getByRole("row").filter({ has: button }).count()) return context.close();
      await tab.keyboard.press("Tab");
      await tab.keyboard.press("Shift+Tab");
      await expect(button).toBeFocused();
      await expect(openTooltip(tab)).toBeVisible();
      await context.close();
    });
