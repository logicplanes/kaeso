import { expect, type Locator, type Page } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";

const ANALYTICS = "/orgs/org_northwind/analytics";

const PRESSES: Record<string, { path: string; on: (tab: Page) => Locator }> = {
  "a row of the list": { path: `${ANALYTICS}?view=list`, on: (tab) => tab.locator("[data-row-index]").getByText("Checkout assistant") },
  "a tile of the board": {
    path: ANALYTICS,
    on: (tab) =>
      tab
        .locator("main")
        .getByRole("button", { name: /^Checkout assistant/ })
        .first(),
  },
};

for (const [what, { path, on }] of Object.entries(PRESSES))
  test(`${what} in Analytics opens, also when an answer draws the page again while the button is down`, async ({ browser, answers }) => {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const tab = await context.newPage();
    await served(tab, answers);
    let send = () => {};
    const held = new Promise<void>((resolve) => (send = resolve));
    await context.route(/\/usage\/span/, async (route) => {
      await held;
      await route.fulfill(await answers.answer(route.request().url(), "GET", null)).catch(() => {});
    });
    await tab.goto(ORIGIN + path);
    const name = on(tab);
    await name.hover();
    await tab.mouse.down();
    const answered = tab.waitForResponse(/\/usage\/span/);
    send();
    await (await answered).finished();
    await tab.waitForTimeout(300);
    await tab.mouse.up();
    await expect(tab).toHaveURL(/[?&]open=proj_checkout/);
    await context.close();
  });
