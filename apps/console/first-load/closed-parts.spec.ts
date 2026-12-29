import { expect, type Browser, type Page, type Route } from "@playwright/test";
import { ORIGIN, served, test, type Answers } from "./answers";
import { late } from "./build";

const project = "/orgs/org_northwind/projects/proj_checkout";

/** The console's Caddy for a file an update took away, and no connection at all. */
const MISSING = (route: Route) => route.fulfill({ status: 404, headers: { "cache-control": "no-store" } });
const OFFLINE = (route: Route) => route.abort("connectionfailed");

/** Opens a page whose device saves data, so what a press opens isn't fetched before the press. Every file not loaded by then fails. */
async function open(browser: Browser, answers: Answers, path: string, name: string, fail: (route: Route) => Promise<void>) {
  const context = await browser.newContext({ reducedMotion: "reduce" });
  const tab = await context.newPage();
  await tab.addInitScript({ content: `Object.defineProperty(navigator, "connection", { configurable: true, value: { saveData: true } })` });
  await served(tab, answers);
  const shell = Promise.all([late.listeners, late.toast].map((file) => tab.waitForResponse((r) => r.url().endsWith(file))));
  await tab.goto(ORIGIN + path);
  await expect(tab.getByRole("heading", { level: 1, name, exact: true })).toBeVisible();
  // A hand on the page: the notices and the menus come at once, not when it is still.
  await tab.evaluate("dispatchEvent(new Event('pointermove'))");
  await shell;
  await tab.waitForLoadState("networkidle");
  const files = { fail: true, asked: 0 };
  await tab.route(/\/assets\/[^?]+\.js(\?|$)/, async (route) => {
    files.asked += 1;
    await (files.fail ? fail(route) : route.fallback());
  });
  return { tab, files };
}

const notice = (tab: Page) => tab.getByText("Part of the console couldn't load").filter({ visible: true }).first();
const reload = (tab: Page) => tab.getByRole("button", { name: "Reload" });
const createKey = (tab: Page) => tab.locator("main").getByRole("button", { name: "Create key" }).first();
const createKeyDialog = (tab: Page) => tab.getByRole("dialog", { name: /Create key/ });

test.describe("a tab that was open while Kaeso was updated", () => {
  test("offers to reload when a press opens what it hasn't loaded yet, and has it then", async ({ browser, answers }) => {
    const { tab, files } = await open(browser, answers, `${project}/keys`, "API keys", MISSING);
    await createKey(tab).click();
    await expect(notice(tab)).toBeVisible();
    await expect(createKeyDialog(tab)).toHaveCount(0);
    files.fail = false;
    await reload(tab).click();
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    await createKey(tab).click();
    await expect(createKeyDialog(tab)).toBeVisible();
    await tab.context().close();
  });

  test("offers to reload in the place of a tab it hasn't loaded yet, and has it then", async ({ browser, answers }) => {
    const { tab, files } = await open(browser, answers, `${project}/models`, "Models", MISSING);
    await tab.getByRole("tab", { name: "Prices" }).click();
    await expect(tab.locator("main").getByText("Part of the console couldn't load")).toBeVisible();
    files.fail = false;
    await reload(tab).click();
    await expect(tab.getByRole("tab", { name: "Prices" })).toHaveAttribute("aria-selected", "true");
    await expect(tab.locator("main").getByRole("toolbar", { name: "Prices" })).toBeVisible();
    await expect(tab.getByText("Part of the console couldn't load")).toHaveCount(0);
    await tab.context().close();
  });
});

test("after a download that failed once, the next press fetches it and takes the notice away", async ({ browser, answers }) => {
  const { tab, files } = await open(browser, answers, `${project}/keys`, "API keys", OFFLINE);
  await createKey(tab).click();
  await expect(notice(tab)).toBeVisible();
  const asked = files.asked;
  files.fail = false;
  await createKey(tab).click();
  await expect(createKeyDialog(tab)).toBeVisible();
  expect(files.asked, "asked for again").toBeGreaterThan(asked);
  await expect(notice(tab)).toHaveCount(0);
  await tab.context().close();
});

test("a button's name shows for whoever was already on it when the code for it came, and goes when they leave", async ({ browser, answers }) => {
  for (const by of ["pointer", "keyboard"]) {
    const context = await browser.newContext({ reducedMotion: "reduce" });
    const tab = await context.newPage();
    await served(tab, answers);
    let arrive = () => {};
    const arrived = new Promise<void>((resolve) => (arrive = resolve));
    await tab.route(/\/assets\/tooltip-root-[^?]+\.js$/, async (route) => {
      await arrived;
      await route.fallback();
    });
    await tab.goto(`${ORIGIN}${project}/keys`);
    const button = tab.getByRole("button", { name: "Collapse sidebar" }).first();
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    if (by === "pointer") await button.hover();
    else {
      await tab.keyboard.press("Tab");
      await button.focus();
    }
    const tooltip = tab.getByRole("tooltip");
    await expect(tooltip).toHaveCount(0);
    arrive();
    await expect(tooltip, by).toContainText("Collapse sidebar");
    if (by === "pointer") await tab.mouse.move(700, 600);
    else await tab.keyboard.press("Tab");
    await expect(tooltip.filter({ hasText: "Collapse sidebar" }), `${by} left`).toHaveCount(0);
    await context.close();
  }
});
