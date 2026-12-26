import { expect } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";
import { toSignIn } from "./build";

const DRAFT = "kaeso:playground-draft:proj_checkout";
const NOTES = { [DRAFT]: "Summarise order 4471", "kaeso:recent": "[]", "kaeso:last": '{"org":"org_northwind"}', "kaeso:theme": "dark" };

// The session ended while no tab was open, so nothing has cleared them yet.
for (const [where, path] of [
  ["one of the console's pages", "/orgs/org_northwind"],
  ["the sign-in", "/sign-in"],
] as const)
  test(`a session that ended leaves no notes behind for whoever opens ${where} next, also when no other file can be loaded`, async ({ browser, answers }) => {
    const context = await browser.newContext({
      storageState: { cookies: [], origins: [{ origin: ORIGIN, localStorage: Object.entries(NOTES).map(([name, value]) => ({ name, value })) }] },
    });
    const tab = await context.newPage();
    await served(tab, answers, false);
    await context.route(
      (url) => url.origin === ORIGIN && url.pathname.endsWith(".js") && !toSignIn.has(url.pathname),
      (route) => route.abort("connectionfailed"),
    );
    await tab.goto(ORIGIN + path);
    await expect(tab.getByRole("textbox", { name: "Email" })).toBeVisible();
    expect(await tab.evaluate("({ ...localStorage })")).toEqual({ "kaeso:theme": "dark", "kaeso:owner": "" });
    await context.close();
  });
