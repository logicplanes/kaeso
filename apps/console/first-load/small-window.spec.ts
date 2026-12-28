import { expect, type Browser, type BrowserContextOptions, type Locator, type Page } from "@playwright/test";
import { ORIGIN, served, test, type Answers } from "./answers";

const org = "/orgs/org_northwind";
const project = `${org}/projects/proj_checkout`;
const SECRET = "sk-kso-secret-value-1234567890";

const PHONE = { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true } satisfies BrowserContextOptions;
const TABLET = { viewport: { width: 1180, height: 820 }, hasTouch: true } satisfies BrowserContextOptions;

const bar = (tab: Page) => tab.locator("[data-page-bar]");
// While one page gives way to the next, both stand in the document for a moment, the leaving one hidden.
const pageBody = (tab: Page) => tab.locator("main [data-frame-body]").filter({ visible: true });
const heading = (tab: Page, name: string) => tab.getByRole("heading", { level: 1, name, exact: true });
const layer = (tab: Page) => tab.locator("[data-phone-layer][data-open]");
const number = (el: Locator, read: string) => el.evaluate((node, name) => (node as unknown as Record<string, number>)[name] ?? 0, read);

/** A measure once there is one: the page may draw an element anew at any moment, and one that has just gone measures nothing. */
async function measured(read: () => Promise<number>): Promise<number> {
  let found = 0;
  await expect.poll(async () => (found = await read())).toBeGreaterThan(0);
  return found;
}

/** How far a text runs over its box, both read in one go; without a box, as in the moment it is drawn anew, there is no answer yet. */
const overflow = (el: Locator) =>
  el.evaluate((node) => {
    const { isConnected, clientWidth, scrollWidth } = node as unknown as { isConnected: boolean; clientWidth: number; scrollWidth: number };
    return isConnected && clientWidth > 0 ? Math.max(0, scrollWidth - clientWidth) : null;
  });

/** What an app for Mac from the time its window had tabs puts into the page before the console runs. */
const MAC = `
  window.kaesoShell = Object.freeze({ platform: "macos", tabs: { saved: null }, post: () => {} });
  new MutationObserver((_, seen) => {
    if (!document.documentElement) return;
    document.documentElement.setAttribute("data-shell", "macos");
    seen.disconnect();
  }).observe(document, { childList: true });`;

/** Opens a page as the first of a visit, after one of the browser's own. */
async function open(browser: Browser, answers: Answers, path: string, options: BrowserContextOptions, script?: string): Promise<Page> {
  const context = await browser.newContext({ reducedMotion: "reduce", ...options });
  const tab = await context.newPage();
  tab.setDefaultTimeout(15_000);
  if (script) await tab.addInitScript({ content: script });
  await served(tab, answers);
  await tab.goto("about:blank");
  await tab.goto(ORIGIN + path);
  return tab;
}

const shapeOnTop = `(() => {
  const at = document.elementFromPoint(innerWidth / 2, innerHeight / 2);
  return !!at?.closest("#boot");
})()`;

test.describe("the shape of a page that a small window shows first", () => {
  for (const [where, script] of [
    ["a browser", undefined],
    ["a window of an older app for Mac", MAC],
  ] as const)
    test(`gives way to the page in ${where}, also in one that is made small later`, async ({ browser, answers }) => {
      for (const start of [900, 1300]) {
        const tab = await open(browser, answers, `${project}/keys`, { viewport: { width: start, height: 800 } }, script);
        await expect(heading(tab, "API keys")).toBeVisible();
        await tab.setViewportSize({ width: 900, height: 800 });
        await expect(tab.locator("#boot"), `opened at ${start}px`).toHaveCount(0);
        expect(await tab.evaluate(shapeOnTop)).toBe(false);
        await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
        await tab.context().close();
      }
    });

  test("gives way on a page that doesn't exist, which says so under a name", async ({ browser, answers }) => {
    const tab = await open(browser, answers, `${org}/analytics/no-such-view`, PHONE);
    await expect(heading(tab, "Not found")).toBeVisible();
    await expect(tab.locator("#boot")).toHaveCount(0);
    await tab.context().close();
  });
});

test("an older app for Mac has the sidebar in a small window too, under its window buttons, and its own button shows and hides the panel", async ({
  browser,
  answers,
}) => {
  const tab = await open(browser, answers, `${project}/keys`, { viewport: { width: 900, height: 800 } }, MAC);
  await tab.addStyleTag({ content: answers.OLDER_MAC_APP });
  await expect(heading(tab, "API keys")).toBeVisible();
  await expect(tab.locator("[data-sidebar-rail]")).toBeVisible();
  await expect(tab.locator("[data-phone-bar]")).toBeHidden();
  expect((await bar(tab).boundingBox())?.y, "the page starts under the buttons of the window").toBeGreaterThanOrEqual(48);
  const panel = tab.locator("[data-sidebar-panel]");
  const press = () => tab.evaluate(`(${String(answers.olderMacApp)})().toggleSidebar()`);
  await press();
  await expect(panel).toHaveAttribute("data-panel-over");
  await press();
  await expect(panel).not.toHaveAttribute("data-panel-over");
  await tab.context().close();
});

test("before its code is in, a small window with a mouse shows the rail and the page beside it where they will stand", async ({ browser, answers }) => {
  for (const width of [900, 700, 480]) {
    const context = await browser.newContext({ reducedMotion: "reduce", viewport: { width, height: 800 } });
    const tab = await context.newPage();
    await served(tab, answers);
    await tab.addInitScript({
      content: `window.shifted = 0;
        new PerformanceObserver((l) => l.getEntries().forEach((e) => (window.shifted += e.value))).observe({ type: "layout-shift", buffered: true });`,
    });
    let arrive = () => {};
    const arrived = new Promise<void>((resolve) => (arrive = resolve));
    await tab.route(/\/assets\/index-[\w-]+\.js$/, async (route) => {
      await arrived;
      await route.fallback();
    });
    await tab.goto(`${ORIGIN}${project}/keys`, { waitUntil: "commit" });
    await expect(tab.locator("#boot")).toBeVisible();
    // The shape's card, drawn by the stylesheet, which stands off the window's edges as the page does.
    const card = await tab.evaluate<string[]>(`(() => {
      const style = getComputedStyle(document.querySelector("#boot"), "::before");
      return [style.left, style.top, style.width];
    })()`);
    arrive();
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    await expect(tab.locator("#boot")).toHaveCount(0);
    const page = await tab.locator("[data-sidebar-follows]").boundingBox();
    expect(card, `at ${width}px`).toEqual([`${page?.x}px`, `${page?.y}px`, `${page?.width}px`]);
    await expect(tab.locator("[data-phone-nav]")).toHaveCount(0);
    expect(await tab.evaluate<number>("window.shifted"), `what moves at ${width}px`).toBeLessThan(0.02);
    await context.close();
  }
});

test("a page has one bar of 48px, in the browser and in the app for Windows and Linux", async ({ browser, answers }) => {
  for (const script of [undefined, `document.addEventListener("DOMContentLoaded", () => document.documentElement.setAttribute("data-shell", "windows"))`]) {
    const tab = await open(browser, answers, `${project}/keys`, PHONE, script);
    await expect(heading(tab, "API keys")).toBeVisible();
    await expect(tab.locator("[data-phone-bar]")).toBeHidden();
    await expect(tab.getByRole("button", { name: "Open navigation" })).toHaveCount(1);
    await expect.poll(() => bar(tab).boundingBox()).toMatchObject({ y: 0, height: 48 });
    await tab.context().close();
  }
});

test("someone who signs in after their session ended gets the page of the link, not the refusals from before", async ({ browser, answers }) => {
  for (const options of [PHONE, { viewport: { width: 1440, height: 900 } }]) {
    const context = await browser.newContext(options);
    const tab = await context.newPage();
    await served(tab, answers, false);
    await tab.goto(`${ORIGIN}${project}/keys`);
    await tab.getByRole("textbox", { name: "Email" }).fill("ada@example.com");
    await tab.keyboard.press("Enter");
    await tab.locator('input[autocomplete="current-password"]').fill("correct horse battery staple");
    await tab.keyboard.press("Enter");
    await expect(heading(tab, "API keys")).toBeVisible();
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    await expect(tab.getByText("This page couldn't load")).toHaveCount(0);
    await context.close();
  }
});

test.describe("turning a tablet, across 1024 and 640px and back", () => {
  const WIDTHS = [820, 600, 820, 1180];
  const turn = async (tab: Page, check: (at: string) => Promise<void>) => {
    for (const width of WIDTHS) {
      await tab.setViewportSize({ width, height: 820 });
      // WebKit names the new width before the page has taken its shape, and a check would read the one it had.
      await tab.waitForFunction((to) => {
        const { innerWidth, requestAnimationFrame } = globalThis as unknown as { innerWidth: number; requestAnimationFrame(then: () => void): number };
        return innerWidth === to && new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(() => drawn(true))));
      }, width);
      await check(`at ${width}px`);
    }
  };

  test("keeps what was typed in a settings page", async ({ browser, answers }) => {
    const tab = await open(browser, answers, "/settings/account/profile", TABLET);
    const name = tab.locator("main").getByRole("textbox").first();
    await name.fill("Ada of the Analytical Engine");
    await turn(tab, async (at) => await expect(name, at).toHaveValue("Ada of the Analytical Engine"));
    await tab.context().close();
  });

  test("keeps a form's open part, its open select and a secret that is shown once", async ({ browser, answers }) => {
    const tab = await open(browser, answers, `${project}/keys?create=true`, TABLET);
    const dialog = tab.getByRole("dialog", { name: /Create key/ });
    await dialog.getByRole("textbox", { name: "Name" }).fill("checkout-web");
    await dialog.getByRole("combobox", { name: "Expires" }).click();
    await turn(tab, async (at) => await expect(tab.getByRole("option", { name: "In 7 days" }), at).toBeVisible());
    await tab.getByRole("option", { name: "In 7 days" }).click();
    await turn(tab, async (at) => await expect(dialog.getByRole("combobox", { name: "Expires" }), at).toHaveText(/In 7 days/));
    const part = dialog.getByRole("button", { name: /^Models and limits/ });
    await part.click();
    await turn(tab, async (at) => await expect(part, at).toHaveAttribute("aria-expanded", "true"));
    await dialog.getByRole("button", { name: "Create key" }).click();
    await turn(tab, async (at) => await expect(tab.getByText(SECRET).first(), at).toBeVisible());
    await tab.context().close();
  });

  test("keeps a list on the row it was scrolled to", async ({ browser, answers }) => {
    const tab = await open(browser, answers, `${project}/keys`, TABLET);
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    const body = pageBody(tab);
    await body.evaluate((el) => ((el as unknown as { scrollTop: number }).scrollTop = 900));
    const atTop = () =>
      tab.evaluate<string>(`(() => {
        const body = [...document.querySelectorAll("main [data-frame-body]")].find((el) => el.offsetParent);
        const top = body.getBoundingClientRect().top;
        return [...body.querySelectorAll("[data-row]")].find((row) => row.getBoundingClientRect().bottom > top + 1)?.dataset.index;
      })()`);
    const row = await atTop();
    expect(Number(row)).toBeGreaterThan(10);
    await turn(tab, async (at) => expect.poll(atTop, { message: `the row at the top ${at}` }).toBe(row));
    await expect.poll(() => number(body, "scrollTop"), "back at its place, to the pixel").toBe(900);
    await tab.context().close();
  });
});

test.describe("back on the first page of a visit", () => {
  const keys = async (browser: Browser, answers: Answers) => {
    const tab = await open(browser, answers, `${project}/keys`, PHONE);
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    return tab;
  };
  const back = (tab: Page) => tab.evaluate("void history.back()");
  /** The entry that back takes instead of the page's own; the code for it arrives after the page. */
  const holds = (tab: Page) => expect.poll(() => tab.evaluate("history.state?.held")).toBe(true);
  const menu = async (tab: Page) => {
    await bar(tab).getByRole("button", { name: "Open navigation" }).tap();
    await expect(layer(tab)).toHaveCount(1);
    await holds(tab);
  };

  test("closes the layer, as often as one opens and after the page has changed its address, and then leaves", async ({ browser, answers }) => {
    const tab = await keys(browser, answers);
    const tabs = tab.getByRole("tablist").first().getByRole("tab");
    let entries = 0;
    for (const turn of [1, 0]) {
      await menu(tab);
      await back(tab);
      await expect(layer(tab)).toHaveCount(0);
      const length = await tab.evaluate<number>("history.length");
      if (entries) expect(length, "a page that changes its address adds no entry").toBe(entries);
      entries = length;
      await tabs.nth(turn).tap();
      await expect(tabs.nth(turn)).toHaveAttribute("aria-selected", "true");
      const address = tab.url();
      await menu(tab);
      await back(tab);
      await expect(layer(tab)).toHaveCount(0);
      expect(tab.url(), "the page stays as it was chosen").toBe(address);
    }
    await back(tab);
    await expect(tab).toHaveURL("about:blank");
    await tab.context().close();
  });

  test("closes the layer also where a row arrives while the browser is on its way back to it", async ({ browser, answers }) => {
    // The browser takes the way forward a moment after the console asks for it, and the page changes in between.
    const row = `const forward = History.prototype.forward;
      History.prototype.forward = function () { forward.call(this); document.body.append(document.createElement("i")); };`;
    const tab = await open(browser, answers, `${project}/keys`, PHONE, row);
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    for (let times = 0; times < 2; times++) {
      await menu(tab);
      const entries = await tab.evaluate<number>("history.length");
      await back(tab);
      await expect(layer(tab)).toHaveCount(0);
      expect(await tab.evaluate("history.length")).toBe(entries);
    }
    await back(tab);
    await expect(tab).toHaveURL("about:blank");
    await tab.context().close();
  });

  test("closes what lies on a form one by one, and asks before the form itself goes", async ({ browser, answers }) => {
    const tab = await keys(browser, answers);
    await bar(tab).getByRole("button", { name: "Create key" }).tap();
    const dialog = tab.getByRole("dialog", { name: /Create key/ });
    await holds(tab);
    await dialog.getByRole("textbox", { name: "Name" }).fill("checkout-web");
    await dialog.getByRole("combobox", { name: "Expires" }).tap();
    await expect(tab.getByRole("option", { name: "In 7 days" })).toBeVisible();
    await back(tab);
    await expect(tab.getByRole("option", { name: "In 7 days" })).toHaveCount(0);
    const question = tab.getByRole("alertdialog");
    for (let times = 0; times < 2; times++) {
      await back(tab);
      await expect(question).toBeVisible();
      await back(tab);
      await expect(question).toHaveCount(0);
      await expect(dialog.getByRole("combobox", { name: "Expires" })).toBeVisible();
    }
    await tab.context().close();
  });

  test("stays on the page as it was chosen where there is nothing before it, as from the home screen", async ({ browser, answers }) => {
    const context = await browser.newContext({ reducedMotion: "reduce", ...PHONE });
    const tab = await context.newPage();
    await served(tab, answers);
    // Takes the place of the browser's own first page, so there is no entry before it.
    await tab.evaluate(`location.replace("${ORIGIN}${project}/keys")`);
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    expect(await tab.evaluate("history.length")).toBe(1);
    const archived = tab.getByRole("tablist").first().getByRole("tab", { name: "Archived" });
    await menu(tab);
    await back(tab);
    await expect(layer(tab)).toHaveCount(0);
    await archived.tap();
    await expect(archived).toHaveAttribute("aria-selected", "true");
    const address = tab.url();
    expect(address).not.toBe(`${ORIGIN}${project}/keys`);
    await back(tab);
    await expect.poll(() => tab.evaluate("!!history.state?.held")).toBe(false);
    expect(tab.url()).toBe(address);
    await expect(archived).toHaveAttribute("aria-selected", "true");
    await tab.reload();
    await expect(archived).toHaveAttribute("aria-selected", "true");
    await context.close();
  });

  test("on the page after it, closes the layer and leads back once more, also where a row arrives in that moment", async ({ browser, answers }) => {
    const tab = await keys(browser, answers);
    // Heard before the console's own listeners: the page changes while the browser stands on the entry the router turns down.
    await tab.context().addInitScript({ content: `addEventListener("popstate", () => document.body.append(document.createElement("i")))` });
    await tab.reload();
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    await menu(tab);
    await layer(tab).locator(`a[href="${project}/limits"]`).tap();
    await expect(heading(tab, "Limits")).toBeVisible();
    await expect(layer(tab)).toHaveCount(0);
    const entries = await tab.evaluate<number>("history.length");
    await bar(tab).getByRole("button", { name: "Open navigation" }).tap();
    await expect(layer(tab)).toHaveCount(1);
    await back(tab);
    await expect(layer(tab)).toHaveCount(0);
    await expect(heading(tab, "Limits")).toBeVisible();
    expect(await tab.evaluate("history.length")).toBe(entries);
    expect(tab.url()).toBe(`${ORIGIN}${project}/limits`);
    await back(tab);
    await expect(heading(tab, "API keys")).toBeVisible();
    await tab.context().close();
  });

  test("asks for a key that is shown once, without loading the page anew", async ({ browser, answers }) => {
    const tab = await keys(browser, answers);
    const asked: string[] = [];
    tab.on("dialog", (dialog) => void (asked.push(dialog.type()), dialog.accept()));
    await tab.evaluate("window.sameDocument = true");
    await bar(tab).getByRole("button", { name: "Create key" }).tap();
    const dialog = tab.getByRole("dialog", { name: /Create key/ });
    await dialog.getByRole("textbox", { name: "Name" }).fill("checkout-web");
    await dialog.getByRole("button", { name: "Create key" }).tap();
    await expect(tab.getByText(SECRET).first()).toBeVisible();
    await back(tab);
    await expect(tab.getByRole("alertdialog", { name: "Did you copy the key?" })).toBeVisible();
    await expect(tab.getByText(SECRET).first()).toBeVisible();
    expect(await tab.evaluate("window.sameDocument")).toBe(true);
    expect(asked, "questions of the browser").toEqual([]);
    await tab.context().close();
  });
});

test("back returns to a list's place, also after the page after it was loaded anew", async ({ browser, answers }) => {
  for (const reload of [false, true]) {
    const tab = await open(browser, answers, `${project}/keys`, { viewport: { width: 1440, height: 700 } });
    await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
    // What remembers a list's place loads after the page; nobody scrolls and leaves before it is in, but a test does.
    await tab.waitForLoadState("networkidle");
    const body = pageBody(tab);
    await body.evaluate((el) => ((el as unknown as { scrollTop: number }).scrollTop = 900));
    await tab.locator(`a[href="${project}/limits"]`).first().click();
    await expect(heading(tab, "Limits")).toBeVisible();
    if (reload) {
      await tab.waitForLoadState("networkidle");
      await tab.reload();
      await expect(heading(tab, "Limits")).toBeVisible();
    }
    await tab.goBack();
    await expect(heading(tab, "API keys")).toBeVisible();
    await expect.poll(() => number(body, "scrollTop"), { message: reload ? "after a reload" : "at once" }).toBe(900);
    await tab.context().close();
  }
});

test("the failed requests keep their place when the most common errors arrive after them, and leave no hole when before", async ({ browser, answers }) => {
  const places: number[] = [];
  for (const late of ["errors", "logs"]) {
    const context = await browser.newContext({ reducedMotion: "reduce", ...PHONE });
    const tab = await context.newPage();
    await served(tab, answers);
    let arrive = () => {};
    const arrived = new Promise<void>((resolve) => (arrive = resolve));
    await tab.route(late === "errors" ? /\/logs\/errors(\?|$)/ : /\/logs(\?|$)/, async (route) => {
      if (route.request().resourceType() !== "document") await arrived;
      await route.fallback();
    });
    await tab.goto(`${ORIGIN}${project}/logs?failed=true`);
    const row = tab.getByRole("grid", { name: "Requests" }).getByRole("row").last();
    const errors = tab.getByRole("list", { name: "Most common errors" });
    const top = async () => (await row.boundingBox())?.y ?? 0;
    if (late === "errors") {
      await expect(row).toContainText("gpt-5.4-mini");
      const before = await measured(top);
      arrive();
      await expect(errors.getByRole("listitem")).toHaveCount(1);
      expect(await measured(top), "drawn first").toBe(before);
    } else {
      await expect(errors.getByRole("listitem")).toHaveCount(1);
      arrive();
      await expect(row).toContainText("gpt-5.4-mini");
    }
    places.push(await measured(top));
    await context.close();
  }
  const [held = 0, close = 0] = places;
  expect(close, "drawn after them").toBeLessThan(held);
});

test("rows keep their height when their figures arrive after them", async ({ browser, answers }) => {
  for (const [path, name] of [
    ["keys", /checkout-web/],
    ["models", /Claude Sonnet/],
  ] as const) {
    const context = await browser.newContext({ reducedMotion: "reduce", ...PHONE });
    const tab = await context.newPage();
    await served(tab, answers);
    let arrive = () => {};
    const arrived = new Promise<void>((resolve) => (arrive = resolve));
    await tab.route(/\/usage(\?|$)/, async (route) => {
      await arrived;
      await route.fallback();
    });
    await tab.goto(`${ORIGIN}${project}/${path}`);
    const row = tab.getByRole("row", { name }).first();
    await expect(row).toBeVisible();
    await expect(row).not.toContainText("$0.00");
    const height = async () => (await row.boundingBox())?.height ?? 0;
    const before = await measured(height);
    arrive();
    await expect(row).toContainText("$0.00");
    expect(await measured(height), path).toBe(before);
    await context.close();
  }
});

test("a provider key's name of 16 letters stands whole in a window 1280px wide, beside when the key was last used, in every language", async ({
  browser,
  answers,
}) => {
  const name = "Production key 1";
  for (const [locale, used, standard] of [
    ["en", "Last used", "Default"],
    ["de", "Zuletzt verwendet", "Standard"],
    ["zh-CN", "上次使用", "默认"],
  ] as const) {
    const context = await browser.newContext({ reducedMotion: "reduce", viewport: { width: 1280, height: 800 } });
    const tab = await context.newPage();
    await tab.addInitScript((to) => localStorage.setItem("kaeso:locale", to), locale);
    await served(tab, answers);
    // The account's language wins over the browser's once the shell's late parts are in: with another one, the page would change it.
    await tab.route(/\/auth\/session(\?|$)/, async (route) => {
      const session = await answers.answer(route.request().url(), "GET", null);
      await route.fulfill({ ...session, body: JSON.stringify({ ...(JSON.parse(session.body) as object), locale }) });
    });
    const at = "2026-10-01T12:00:00Z";
    const key = { id: "cred_1", name, provider: "gemini-enterprise", is_default: true, key_id: "mk_1", last4: "9f3c", auth_method: "api_key", projects: [] };
    await tab.route(/\/credentials(\?|$)/, (route) =>
      route.fulfill({ json: { data: [{ ...key, created_at: at, updated_at: at, last_used_at: at, created_by: { kind: "user", id: "user_ada" } }] } }),
    );
    await tab.goto(`${ORIGIN}${org}/providers`);
    await expect(tab.getByRole("columnheader", { name: used })).toBeVisible();
    const text = tab.getByText(name, { exact: true });
    await expect(text).toBeVisible();
    await expect(tab.getByRole("row", { name })).toContainText(standard);
    await expect(tab.locator("html")).toHaveAttribute("lang", locale);
    await expect.poll(() => overflow(text), { message: `${locale}: pixels of the name that are cut` }).toBe(0);
    await context.close();
  }
});

test("a dialog of pages keeps one height on a phone while its rows change", async ({ browser, answers }) => {
  const tab = await open(browser, answers, `${project}/models`, PHONE);
  await tab
    .locator("main")
    .getByRole("button", { name: /Add models?/ })
    .first()
    .tap();
  const dialog = tab.getByRole("dialog");
  const height = () => number(dialog, "offsetHeight");
  let before = 0;
  await expect.poll(async () => (before = await height())).toBeGreaterThan(400);
  await dialog.locator("input:visible").first().fill("nothing has this name");
  await expect(dialog.getByText("Try another name, or include deprecated models.")).toBeVisible();
  expect(await measured(height)).toBe(before);
  await tab.context().close();
});

test("the browser reads the console as an app of its own, without the browser's frame", async ({ browser, answers, browserName }) => {
  test.skip(browserName !== "chromium", "Only Chromium says how it read the manifest.");
  const tab = await open(browser, answers, "/sign-in", PHONE);
  const session = await tab.context().newCDPSession(tab);
  const read = (await session.send("Page.getAppManifest")) as { url: string; errors: unknown[]; manifest?: Record<string, unknown> };
  expect(read.errors).toEqual([]);
  expect(read.url).toBe(`${ORIGIN}/site.webmanifest`);
  expect(read.manifest).toMatchObject({ display: "kStandalone", name: "Kaeso", startUrl: `${ORIGIN}/` });
  await tab.context().close();
});
