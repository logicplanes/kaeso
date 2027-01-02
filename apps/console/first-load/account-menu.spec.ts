import { expect, type Page } from "@playwright/test";
import { ORIGIN, served, sessionAs, test, type Answers } from "./answers";

const ORG = "/orgs/org_northwind";
const GEAR = { name: "Settings", exact: true };

interface Person {
  memberships: unknown[];
  feedback: boolean;
}

/** Opens a tab for somebody whose session differs from the owner's as `of` says. */
async function signedInAs(tab: Page, answers: Answers, of: (session: Person) => Partial<Person>, memberships?: unknown[]) {
  await served(tab, answers);
  await sessionAs(tab, answers, of);
  if (memberships) await tab.context().route(/\/me\/memberships$/, (route) => route.fulfill({ json: { data: memberships } }));
}

test("the menu under one's picture has feedback, the way to another instance and the sign-out in one even list, and not Settings", async ({
  browser,
  answers,
}) => {
  const context = await browser.newContext();
  const tab = await context.newPage();
  await tab.addInitScript(() => Object.assign(globalThis, { kaesoShell: { platform: "macos", tabs: { saved: null }, post: () => {} } }));
  await signedInAs(tab, answers, () => ({ feedback: true }));
  await tab.goto(`${ORIGIN}${ORG}/projects`);
  await tab.getByRole("button", { description: "Sign out and more" }).click();
  const rows = tab.getByRole("menu").getByRole("menuitem");
  await expect(rows).toHaveText(["Send feedback", "Switch", "Sign out"]);
  const boxes = await Promise.all((await rows.all()).map((row) => row.boundingBox()));
  const gaps = boxes.slice(1).map((box, i) => Math.round((box?.y ?? NaN) - (boxes[i]?.y ?? NaN) - (boxes[i]?.height ?? NaN)));
  expect(gaps, "every row stands directly under the one before").toEqual([0, 0]);
  await context.close();
});

test("a menu whose code comes while its button is still held down opens, and stays open when the button is let go", async ({ browser, answers }) => {
  const context = await browser.newContext();
  const tab = await context.newPage();
  await signedInAs(tab, answers, () => ({}));
  let send = () => {};
  const held = new Promise<void>((resolve) => (send = resolve));
  await context.route(/\/assets\/sidebar-menus-/, async (route) => {
    await held;
    await route.fallback();
  });
  await tab.goto(`${ORIGIN}${ORG}/projects`);
  await tab.getByRole("button", { description: "Sign out and more" }).hover();
  await tab.mouse.down();
  const came = tab.waitForResponse(/\/assets\/sidebar-menus-/);
  send();
  await came;
  // The code runs and the sidebar is drawn again while the button is down.
  await tab.waitForTimeout(500);
  await tab.mouse.up();
  await tab.waitForTimeout(500);
  await expect(tab.getByRole("menu").getByRole("menuitem", { name: "Sign out" })).toBeVisible();
  await context.close();
});

for (const [whose, description] of Object.entries({ "one's own menu": "Sign out and more", "the organizations' menu": "Switch or create an organization" }))
  test(`${whose}, asked for with Enter before any of its code is there, opens when all of it comes at once`, async ({ browser, answers }) => {
    const context = await browser.newContext();
    const tab = await context.newPage();
    await signedInAs(tab, answers, () => ({}));
    let send = () => {};
    const held = new Promise<void>((resolve) => (send = resolve));
    // The console's file with the menus' entries, and the library's with the menu itself.
    const files = [/\/assets\/sidebar-menus-/, /\/assets\/sidebar-menu-/];
    for (const file of files)
      await context.route(file, async (route) => {
        await held;
        await route.fallback();
      });
    const asked = Promise.all(files.map((file) => tab.waitForRequest(file)));
    await tab.goto(`${ORIGIN}${ORG}/projects`, { waitUntil: "commit" });
    const button = tab.getByRole("button", { description });
    await button.focus();
    await tab.keyboard.press("Enter");
    await asked;
    await expect(tab.getByRole("menu")).toHaveCount(0);
    send();
    await expect(tab.getByRole("menu").locator('[role^="menuitem"]').first()).toBeVisible();
    await context.close();
  });

const PEOPLE: Record<string, { path: string; of: (session: Person) => Partial<Person>; memberships?: unknown[] }> = {
  "an owner": { path: `${ORG}/projects`, of: () => ({}) },
  "a guest with few rights": {
    path: `${ORG}/projects/proj_checkout/settings`,
    of: ({ memberships }) => ({ memberships: memberships.map((each) => ({ ...(each as object), rights: [], project_rights: [] })) }),
  },
  "somebody who belongs to no organization": { path: "/", of: () => ({ memberships: [] }), memberships: [] },
};
const WINDOWS = {
  "a computer": { viewport: { width: 1440, height: 900 } },
  "a computer with the sidebar hidden": { viewport: { width: 1440, height: 900 }, hidden: true },
  "a tablet": { viewport: { width: 820, height: 1180 }, hasTouch: true, isMobile: true },
  "the app for Mac": { viewport: { width: 1200, height: 800 }, mac: true },
};

for (const [who, { path, of, memberships }] of Object.entries(PEOPLE)) {
  for (const [where, { hidden, mac, ...window }] of Object.entries(WINDOWS) as [
    string,
    { viewport: { width: number; height: number }; hidden?: boolean; mac?: boolean },
  ][])
    test(`${who} on ${where} has Settings one press away, without a menu`, async ({ browser, answers }) => {
      const context = await browser.newContext(window);
      const tab = await context.newPage();
      if (hidden) await tab.addInitScript(() => (globalThis as unknown as { localStorage: Storage }).localStorage.setItem("kaeso:sidebar", "true"));
      if (mac) await tab.addInitScript(() => Object.assign(globalThis, { kaesoShell: { platform: "macos", tabs: { saved: null }, post: () => {} } }));
      await signedInAs(tab, answers, of, memberships);
      await tab.goto(ORIGIN + path);
      const gear = tab.locator("[data-sidebar-rail]").getByRole("link", GEAR);
      await expect(gear).toBeVisible();
      await tab.waitForLoadState("networkidle");
      // A finger's first press brings the settings' list over the page.
      if (window.viewport.width < 1080) await gear.tap();
      else await gear.click();
      if (window.viewport.width >= 1080) await expect(tab).toHaveURL(/\/settings\//);
      await expect(tab.getByRole("link", { name: "Profile", exact: true })).toBeVisible();
      await context.close();
    });

  test(`${who} on a phone has Settings among the areas of the menu`, async ({ browser, answers }) => {
    const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
    const tab = await context.newPage();
    await signedInAs(tab, answers, of, memberships);
    await tab.goto(ORIGIN + path);
    await tab.getByRole("button", { name: "Open navigation" }).first().tap();
    const menu = tab.getByRole("dialog", { name: "Navigation" });
    await menu.getByRole("button", { name: "Settings", exact: true }).tap();
    await expect(menu.getByRole("link", { name: "Profile", exact: true })).toBeVisible();
    await context.close();
  });
}
