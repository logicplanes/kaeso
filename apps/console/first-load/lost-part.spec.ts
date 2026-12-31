import { expect, type Browser, type BrowserContextOptions, type Page } from "@playwright/test";
import { ORIGIN, served, test, type Answers } from "./answers";
import { file, late } from "./build";

const PROJECT = "/orgs/org_northwind/projects/proj_checkout";
const LOST = "Part of the console couldn't load";

/** Opens the console while the server has none of `files`, as after an update or without a connection, until `back`. */
async function without(browser: Browser, answers: Answers, path: string, files: string[], updated = false, options: BrowserContextOptions = {}) {
  const context = await browser.newContext({ reducedMotion: "reduce", ...options });
  const tab = await context.newPage();
  let gone = true;
  await served(tab, answers);
  await context.route(
    (url) => url.origin === ORIGIN && (files.includes(url.pathname) || url.pathname === "/"),
    (route) => {
      const { pathname } = new URL(route.request().url());
      if (pathname === "/") {
        const { contentType, body } = file(pathname);
        return route.fulfill({
          contentType,
          body: updated && !route.request().isNavigationRequest() ? body.toString().replaceAll("/assets/index-", "/assets/index-newer-") : body,
        });
      }
      return gone ? route.fulfill({ status: 404, contentType: "text/plain", body: "" }) : route.fallback();
    },
  );
  await tab.goto(ORIGIN + path);
  await expect(tab.locator("main h1").first()).toBeVisible();
  return { tab, back: () => void (gone = false) };
}

/** What stands in the page where a part couldn't load. */
const lost = (tab: Page) => tab.locator("main").getByRole("alert").filter({ hasText: LOST });
const search = (tab: Page) => tab.getByRole("dialog").getByRole("combobox");

test("search that couldn't load says so, and the next press opens it once its file can be had", async ({ browser, answers }) => {
  const { tab, back } = await without(browser, answers, `${PROJECT}/keys`, [late["palette-ui"]]);
  await tab.waitForLoadState("networkidle");
  await tab.keyboard.press("ControlOrMeta+k");
  await expect(tab.getByText(LOST).first()).toBeVisible({ timeout: 20_000 });
  await expect(tab.getByRole("heading", { level: 1, name: "API keys" })).toBeVisible();
  back();
  await tab.keyboard.press("ControlOrMeta+k");
  await expect(search(tab)).toBeVisible();
  await expect(tab.getByText(LOST)).toHaveCount(0);
  await tab.context().close();
});

const PHONE = { viewport: { width: 390, height: 844 }, hasTouch: true } satisfies BrowserContextOptions;

// In the menu: the page behind it has a search of its own.
const menuSearch = (tab: Page) => tab.getByRole("dialog", { name: "Navigation" }).getByRole("searchbox", { name: "Search" });

/** A letter in the phone menu's search while its code can't be had, and the rest of the word once it can. */
async function searchedAgain(tab: Page, back: () => void) {
  const field = menuSearch(tab);
  await field.pressSequentially("w");
  await expect(tab.getByText(/^The search couldn't be loaded/).first()).toBeVisible({ timeout: 20_000 });
  back();
  await field.pressSequentially("ebhooks");
  await expect(tab.getByRole("button", { name: /^Webhooks/ })).toBeVisible();
}

for (const name of ["late-windows", "phone-search"] as const)
  test(`the phone menu's search finds with the next letter once ${name} can be had`, async ({ browser, answers }) => {
    const { tab, back } = await without(browser, answers, `${PROJECT}/keys`, [late[name]], false, PHONE);
    await tab.getByRole("button", { name: "Open navigation" }).click();
    await searchedAgain(tab, back);
    await tab.context().close();
  });

test("the phone menu's search finds with the next letter after the connection was lost in the page's first seconds", async ({ browser, answers }) => {
  const { tab, back } = await without(browser, answers, `${PROJECT}/keys`, [late["late-windows"]], false, PHONE);
  await tab.getByRole("button", { name: "Open navigation" }).click();
  await expect(menuSearch(tab)).toBeVisible();
  let cut = true;
  await tab.route("**/*", (route) => (cut ? route.abort("internetdisconnected") : route.fallback()));
  await searchedAgain(tab, () => {
    cut = false;
    back();
  });
  await tab.context().close();
});

// A connection comes back while a request from before is still failing: whoever asks then must not go down with it.
for (const [what, name, says] of [
  ["search", "palette-ui", LOST],
  ["the phone menu's search", "phone-search", /^The search couldn't be loaded/],
] as const)
  test(`${what} opens for whoever asks while an older request for its file still fails`, async ({ browser, answers }) => {
    const phone = name === "phone-search";
    const { tab, back } = await without(browser, answers, `${PROJECT}/keys`, [late[name]], false, phone ? PHONE : {});
    await tab.waitForLoadState("networkidle");
    if (phone) await tab.getByRole("button", { name: "Open navigation" }).click();
    const ask = (letters: string) => (phone ? menuSearch(tab).pressSequentially(letters) : tab.keyboard.press("ControlOrMeta+k"));
    await ask("w");
    await expect(tab.getByText(says).first()).toBeVisible({ timeout: 20_000 });
    // The first press begins its code before the letter, and each try asks twice.
    let [asked, fail] = [0, () => {}];
    const failing = new Promise<void>((resolve) => (fail = resolve));
    let older = true;
    await tab.context().route(`**${late[name]}`, async (route) => {
      if (!older) return route.fallback();
      if (++asked === 2 || phone) await failing;
      await route.fulfill({ status: 404, contentType: "text/plain", body: "" }).catch(() => {});
    });
    if (phone) await ask("e");
    else await tab.keyboard.press("Control");
    await expect.poll(() => asked).toBe(phone ? 1 : 2);
    older = false;
    back();
    await ask("bhooks");
    fail();
    await expect(phone ? tab.getByRole("button", { name: /^Webhooks/ }) : search(tab)).toBeVisible();
    await tab.context().close();
  });

test("one setting that couldn't load leaves the others, and comes with another try", async ({ browser, answers }) => {
  const { tab, back } = await without(browser, answers, `${PROJECT}/settings`, [late["allowed-networks"]]);
  await expect(lost(tab)).toBeVisible({ timeout: 20_000 });
  const name = tab.getByRole("textbox", { name: "Project name" });
  await name.fill("Checkout, renamed");
  back();
  await lost(tab).getByRole("button", { name: "Try again" }).click();
  await expect(tab.getByRole("button", { name: "Edit allowed networks" })).toBeVisible();
  await expect(lost(tab)).toHaveCount(0);
  await expect(name).toHaveValue("Checkout, renamed");
  await tab.context().close();
});

test("after an update a part that is gone says so and offers to reload", async ({ browser, answers }) => {
  const { tab } = await without(browser, answers, `${PROJECT}/settings`, [late["allowed-networks"]], true);
  await expect(lost(tab).getByText(/^Kaeso was updated since you opened it/)).toBeVisible({ timeout: 20_000 });
  await expect(lost(tab).getByRole("button", { name: "Reload" })).toBeVisible();
  await expect(lost(tab).getByRole("button", { name: "Try again" })).toHaveCount(0);
  await tab.context().close();
});

test("notices whose code was lost show again once it can be had", async ({ browser, answers }) => {
  const { tab, back } = await without(browser, answers, `${PROJECT}/keys`, [late.toast, late["palette-ui"]]);
  // Their code has been asked for, and asked for again, by the time the page has nothing left to load.
  await tab.waitForLoadState("networkidle");
  back();
  await tab.context().route(`**${late["palette-ui"]}`, (route) => route.fulfill({ status: 404, contentType: "text/plain", body: "" }));
  await tab.keyboard.press("ControlOrMeta+k");
  await expect(tab.getByText(LOST).first()).toBeVisible({ timeout: 20_000 });
  await tab.context().close();
});
