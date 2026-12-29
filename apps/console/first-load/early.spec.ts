import { expect, type Browser, type Page as Tab } from "@playwright/test";
import { ORIGIN, served, test, type Answers } from "./answers";
import { askedBeforeContent, earlyLeft, firstTheme, noteContent, noteFirstTheme } from "./browser.js";
import { file, late, packed } from "./build";
import { CODE, NAMED, PAGES, ROUNDS, type Page } from "./pages";

interface Opened {
  /** How often the page had to hear from the gateway before its content stood there. */
  rounds: number;
  asked: string[];
  /** What was asked for early and never used. */
  left: string[];
  /** The console's own files that were asked for before the content stood there, and what they weigh packed. */
  code: string[];
  kB: number;
}

/** Opens a page and holds the gateway's answers back until nothing more is asked for; then all of them come, which is one round. */
async function opened(browser: Browser, answers: Answers, page: Page): Promise<Opened> {
  answers.serve(ORIGIN + page.path, true);
  const context = await browser.newContext();
  const tab = await context.newPage();
  const asked: string[] = [];
  let held: (() => void)[] = [];
  let files = 0;
  let moved = Date.now();
  await context.addInitScript(noteContent, page.shows);
  await context.route("**/*", async (route) => {
    const request = route.request();
    const { pathname, search, origin } = new URL(request.url());
    if (origin !== ORIGIN) return route.abort();
    moved = Date.now();
    if (pathname.startsWith("/platform/")) {
      asked.push(`${request.method()} ${pathname.slice("/platform/v1/".length)}${search}`);
      await new Promise<void>((resolve) => held.push(resolve));
      return route.fulfill(await answers.answer(request.url(), request.method(), request.postData())).catch(() => {});
    }
    files++;
    await route.fulfill(file(pathname)).catch(() => {});
    files--;
    moved = Date.now();
  });
  await tab.goto(ORIGIN + page.path, { waitUntil: "commit" });
  const content = tab.locator("main").getByText(page.shows).first();
  let rounds = 0;
  while (!(await content.isVisible())) {
    if (Date.now() - moved > 15_000) throw new Error(`${page.name} stands still without "${page.shows}" after ${rounds} rounds`);
    if (held.length && !files && Date.now() - moved > 400) {
      rounds++;
      for (const go of held) go();
      held = [];
      moved = Date.now();
    }
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  const left = (await tab.evaluate(earlyLeft)) ?? [];
  for (const go of held) go();
  held = [];
  // Counted by the page's own clock: how long this took to see the content says nothing about the console.
  while (files) await new Promise((resolve) => setTimeout(resolve, 20));
  const before = [...new Set(await tab.evaluate(askedBeforeContent))];
  await context.close();
  return { rounds, asked, left, code: before, kB: before.reduce((sum, path) => sum + packed(path), 0) / 1024 };
}

for (const page of [...PAGES, ...NAMED].filter(({ name }) => name in ROUNDS))
  test(`${page.name}: its content waits for no more rounds of answers and no more code than it needs, and nothing is asked twice`, async ({
    browser,
    answers,
    browserName,
  }) => {
    test.skip(browserName !== "chromium", "What the console asks for is the same in every browser.");
    const { rounds, asked, left, code, kB } = await opened(browser, answers, page);
    expect(answers.missing(), "not answered by src/test/first-load.ts").toEqual([]);
    expect(rounds, asked.join("\n")).toBeLessThanOrEqual(ROUNDS[page.name] ?? 0);
    const most = CODE[page.name];
    if (most) {
      const heaviest = code.sort((a, b) => packed(b) - packed(a)).map((path) => `${(packed(path) / 1024).toFixed(1)} kB ${path}`);
      expect(Math.round(kB), `kB of code before the content, in ${code.length} files:\n${heaviest.join("\n")}`).toBeLessThanOrEqual(most.kB);
      expect(code.length, "files of code before the content").toBeLessThanOrEqual(most.files);
    }
    expect(
      asked.filter((each, i) => asked.indexOf(each) !== i),
      "asked twice",
    ).toEqual([]);
    expect(left, "asked for early, and never used").toEqual([]);
  });

test("what a page asked for before a sign-in is asked for again after it", async ({ browser, answers }) => {
  const context = await browser.newContext();
  const tab = await context.newPage();
  await served(tab, answers, false);
  const asked: string[] = [];
  tab.on("request", (request) => void (request.url().endsWith("/orgs/org_northwind/providers") && asked.push(request.url())));
  await tab.goto(`${ORIGIN}/orgs/org_northwind/projects/proj_checkout/limits`);
  await tab.getByRole("textbox", { name: "Email" }).fill("owner@example.com");
  expect(asked, "by the address, signed out").toHaveLength(1);
  expect(await tab.evaluate(earlyLeft)).toBeUndefined();
  await signIn(tab);
  await expect(tab.locator("main").getByText("$12.50 of $50.00").first()).toBeVisible();
  expect(asked, "by the console, signed in").toHaveLength(2);
  await context.close();
});

// What is asked for early can be there before the font is, and then its lines must break where they will in Inter.
test("the month's budget on an overview stands as high before Inter is there as after", async ({ browser, answers }) => {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const tab = await context.newPage();
  await served(tab, answers);
  const month = new Date(Date.UTC(new Date().getUTCFullYear(), new Date().getUTCMonth(), 1)).toISOString();
  const resets = new Date(Date.now() + 3.5 * 86_400_000).toISOString();
  await context.route(/\/projects\/proj_checkout\/limits\?/, async (route) => {
    const { status, body } = await answers.answer(route.request().url(), "GET", null);
    const [limit] = (JSON.parse(body) as { data: object[] }).data;
    const spend = { ...limit, kind: "spend_budget", period: "month", window_start: month, resets_at: resets, amount: "50.00", used: "0.00702", rolling: null };
    await route.fulfill({ status, json: { data: [{ ...spend, models: [], providers: [] }], has_more: false, next_cursor: null } });
  });
  let arrive = () => {};
  const inter = new Promise<void>((resolve) => (arrive = resolve));
  await context.route(/\/inter-[\w-]+\.woff2$/, async (route) => {
    await inter;
    await route.fulfill(file(new URL(route.request().url()).pathname));
  });
  await tab.goto(`${ORIGIN}/orgs/org_northwind/projects/proj_checkout`, { waitUntil: "commit" });
  const budget = tab.getByText("of $50.00").locator("xpath=ancestor::section[1]");
  await expect(budget).toBeVisible();
  const before = (await budget.boundingBox())?.height;
  arrive();
  await tab.waitForFunction("document.fonts.check('14px \"Inter Variable\"')");
  expect((await budget.boundingBox())?.height).toBe(before);
  await context.close();
});

test("the shell's notices come also while a page waits for an answer that never comes, and nobody touches it", async ({ browser, answers }) => {
  const context = await browser.newContext();
  const tab = await context.newPage();
  await served(tab, answers);
  await context.route(/\/orgs\/org_northwind\/credentials/, () => {});
  const notices = tab.waitForResponse((response) => response.url().endsWith(late.listeners), { timeout: 15_000 });
  await tab.goto(`${ORIGIN}/orgs/org_northwind/providers`);
  await notices;
  await expect(tab.getByRole("button", { name: "Add provider key" })).toHaveCount(0);
  await context.close();
});

// Between two answers, and while a page's own code comes, nothing is asked of the gateway: that isn't the end of it.
for (const { name, path, shows } of PAGES.filter(({ path }) => path.startsWith("/orgs/")))
  test(`${name}: what a press may need is asked for after the content, however slowly the page's own files come`, async ({ browser, answers }) => {
    const context = await browser.newContext();
    const tab = await context.newPage();
    await served(tab, answers);
    await context.addInitScript(noteContent, shows);
    await context.route(/\/assets\/.*\.js$/, async (route) => {
      await new Promise((resolve) => setTimeout(resolve, 200));
      await route.fallback();
    });
    const menus = tab.waitForResponse((response) => response.url().includes("/assets/sidebar-menus-"));
    await tab.goto(ORIGIN + path, { waitUntil: "commit" });
    await expect(tab.locator("main").getByText(shows).first()).toBeVisible();
    await menus;
    expect((await tab.evaluate(askedBeforeContent)).filter((file) => /\/(sidebar-menus|listeners)-/.test(file))).toEqual([]);
    await context.close();
  });

// A finger gives no sign before its press, and the menu is a phone's way to every other page.
test("a phone's menu is asked for as soon as the page has its answers, before what waits until the page is still", async ({ browser, answers }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  const tab = await context.newPage();
  await served(tab, answers);
  const asked: string[] = [];
  tab.on("request", (request) => void asked.push(new URL(request.url()).pathname));
  const notices = tab.waitForRequest((request) => request.url().endsWith(late.listeners));
  await tab.goto(`${ORIGIN}/orgs/org_northwind/projects`);
  await notices;
  const at = (file: RegExp) => asked.findIndex((path) => file.test(path));
  expect(at(/\/sidebar-menus-/)).toBeGreaterThan(at(/\/orgs\/org_northwind\/projects$/));
  expect(at(/\/sidebar-menus-/)).toBeLessThan(at(/\/listeners-/));
  await context.close();
});

async function signIn(tab: Tab): Promise<void> {
  await tab.keyboard.press("Enter");
  await tab.locator('input[type="password"]').fill("correct horse battery staple");
  await tab.keyboard.press("Enter");
}

for (const theme of ["dark", "light"] as const)
  test(`someone who chose ${theme} never sees the other one first`, async ({ browser, answers }) => {
    const context = await browser.newContext({
      colorScheme: theme === "dark" ? "light" : "dark",
      storageState: { cookies: [], origins: [{ origin: ORIGIN, localStorage: [{ name: "kaeso:theme", value: theme }] }] },
    });
    const tab = await context.newPage();
    await served(tab, answers);
    // Without any of the console's code, all there is comes from the page, its styles and the script before them.
    await context.route(
      (url) => /\/assets\/.*\.js$/.test(url.pathname) && !/\/theme-init-[\w-]+\.js$/.test(url.pathname),
      (route) => route.abort("connectionfailed"),
    );
    await tab.addInitScript(noteFirstTheme);
    await tab.goto(`${ORIGIN}/orgs/org_northwind`);
    const { theme: first, ground } = await tab.evaluate(firstTheme);
    expect(first).toBe(theme);
    expect(ground).toHaveLength(3);
    if (theme === "dark") expect(Math.max(...ground)).toBeLessThan(40);
    else expect(Math.min(...ground)).toBeGreaterThan(230);
    await context.close();
  });
