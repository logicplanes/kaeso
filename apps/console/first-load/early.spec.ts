import { readdirSync } from "node:fs";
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

/** Opens a page and holds the gateway's answers back until nothing more has been asked for this long; then all of them come, which is one round. */
async function opened(browser: Browser, answers: Answers, page: Page, quiet = 400): Promise<Opened> {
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
    if (held.length && !files && Date.now() - moved > quiet) {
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

function noMoreCode(page: Page, code: string[], kB: number): void {
  const most = CODE[page.name];
  if (!most) return;
  const heaviest = code.sort((a, b) => packed(b) - packed(a)).map((path) => `${(packed(path) / 1024).toFixed(1)} kB ${path}`);
  expect(Math.round(kB), `kB of code before the content, in ${code.length} files:\n${heaviest.join("\n")}`).toBeLessThanOrEqual(most.kB);
  expect(code.length, "files of code before the content").toBeLessThanOrEqual(most.files);
}

// On a slow line the console stands before its page does. What it loads for later then takes the line from that page.
for (const page of PAGES.filter(({ name }) => /overview|logs/.test(name)))
  test(`${page.name}: what is for later waits for the content also where the answers take seconds`, async ({ browser, answers, browserName }) => {
    test.skip(browserName !== "chromium", "What the console asks for is the same in every browser.");
    const { code, kB } = await opened(browser, answers, page, 2500);
    noMoreCode(page, code, kB);
  });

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
    noMoreCode(page, code, kB);
    expect(
      asked.filter((each, i) => asked.indexOf(each) !== i),
      "asked twice",
    ).toEqual([]);
    expect(left, "asked for early, and never used").toEqual([]);
  });

// Every page of an organization and a project, by the files its address comes from, so a new one is opened here too.
const NAMES: Record<string, string[]> = {
  $org: ["org_northwind"],
  $project: ["proj_checkout"],
  $view: ["models"],
  $alias: ["al_fast", "new", "new?from=al_fast"],
};
const ADDRESSES = readdirSync("src/routes/_app/orgs", { recursive: true, encoding: "utf8" })
  .filter((name) => name.endsWith(".tsx") && !/(^|\/)(-[^/]*|route\.tsx)$/.test(name))
  .map((name) => name.replace(/(\/index)?\.tsx$/, "").split(/[/.]/))
  .reduce<string[]>(
    (all, parts) => [
      ...all,
      ...parts.reduce((paths, part) => paths.flatMap((path) => (NAMES[part] ?? [part.replace(/_$/, "")]).map((name) => `${path}/${name}`)), ["/orgs"]),
    ],
    [],
  );

test("no page leaves an answer that was asked for early", async ({ browser, answers, browserName }) => {
  test.skip(browserName !== "chromium", "What the console asks for is the same in every browser.");
  test.slow();
  expect(ADDRESSES).toContain("/orgs/org_northwind/projects/proj_checkout/models/aliases/new");
  const left: Record<string, string[]> = {};
  const toOpen = [...ADDRESSES];
  const openRest = async () => {
    for (let path = toOpen.pop(); path; path = toOpen.pop()) {
      const context = await browser.newContext();
      const tab = await context.newPage();
      await served(tab, answers);
      await tab.goto(ORIGIN + path);
      // Six pages open at once, beside three other tests.
      await expect(tab.locator("main h1").first(), path).toBeVisible({ timeout: 20_000 });
      await tab.waitForLoadState("networkidle");
      expect(new URL(tab.url()).pathname, "opened, and not led elsewhere").toBe(path.replace(/\?.*/, ""));
      const nobodys = await tab.evaluate(earlyLeft);
      if (nobodys?.length !== 0) left[path] = nobodys ?? ["thrown away"];
      await context.close();
    }
  };
  await Promise.all(Array.from({ length: 6 }, openRest));
  expect(left).toEqual({});
});

test("a route that isn't there is asked for as often as without the early question, and nothing is left running", async ({ browser, answers }) => {
  const context = await browser.newContext();
  const tab = await context.newPage();
  await served(tab, answers);
  const gone = "/orgs/org_northwind/projects/proj_checkout/models/aliases/al_gone";
  await context.route(/\/platform\/.*\/aliases\/al_gone$/, (route) =>
    route.fulfill({ status: 404, headers: { "cache-control": "no-store" }, json: { error: { type: "not_found", message: "No such alias." } } }),
  );
  const running = new Set<string>();
  const asked: string[] = [];
  tab.on(
    "request",
    (request) => void (running.add(request.url()), request.url().endsWith("/platform/v1" + gone.replace("/models", "")) && asked.push(request.url())),
  );
  for (const ends of ["requestfinished", "requestfailed"] as const) tab.on(ends as "requestfinished", (request) => void running.delete(request.url()));
  await tab.goto(ORIGIN + gone);
  await expect(tab.getByRole("button", { name: "Try again" })).toBeVisible();
  await expect.poll(() => [...running], { timeout: 10_000 }).toEqual([]);
  // The page's loader and the page itself; the early answer is the first of them.
  expect(asked).toHaveLength(2);
  await context.close();
});

const BOARDS = [
  { path: "/orgs/org_northwind/analytics", asks: "/orgs/org_northwind/usage/split", shows: "GPT-6.2 Sol" },
  { path: "/orgs/org_northwind/projects/proj_checkout", asks: "/projects/proj_checkout/overview", shows: "gpt-5.4-mini" },
  { path: "/orgs/org_northwind/projects/proj_checkout/analytics", asks: "/projects/proj_checkout/usage/split", shows: "GPT-6.2 Sol" },
];
// What each of them takes the right to see from: the session for the organization, `my-rights` for a project.
const USAGE = /^(usage|costs)\.(org\.)?view$/;

for (const { path, asks, shows } of BOARDS)
  test(`the figures of ${path} are asked for once, before the console's code is in, and never without the right to them`, async ({ browser, answers }) => {
    for (const may of [true, false]) {
      const context = await browser.newContext();
      const tab = await context.newPage();
      await served(tab, answers);
      let code = () => {};
      const codeIsIn = new Promise<void>((resolve) => (code = resolve));
      await context.route(/\/assets\/(?!theme-init).*\.js$/, async (route) => {
        await codeIsIn;
        await route.fallback();
      });
      if (!may)
        await context.route(/\/(auth\/session|my-rights)$/, async (route) => {
          const { body, ...answer } = await answers.answer(route.request().url(), "GET", null);
          const without = JSON.parse(body, (key, value: unknown) =>
            /rights$/.test(key) && Array.isArray(value)
              ? value.filter((each: string | { right: string }) => !USAGE.test(typeof each === "string" ? each : each.right))
              : value,
          ) as unknown;
          await route.fulfill({ ...answer, body: JSON.stringify(without) });
        });
      const asked: string[] = [];
      tab.on("request", (request) => void (new URL(request.url()).pathname.endsWith(asks) && asked.push(request.url())));
      const rights = tab.waitForResponse((response) => response.url().endsWith(path.includes("/projects/") ? "/my-rights" : "/auth/session"));
      await tab.goto(ORIGIN + path, { waitUntil: "commit" });
      await rights;
      if (may) await expect.poll(() => asked.length, { message: "before the code" }).toBe(1);
      code();
      if (may) await expect(tab.locator("main").getByText(shows).first()).toBeVisible();
      else await expect(tab.locator("main h1").first()).toBeVisible();
      await tab.waitForLoadState("networkidle");
      expect(asked, may ? "asked for once" : "without the right").toHaveLength(may ? 1 : 0);
      if (may) expect(await tab.evaluate(earlyLeft), "asked for early, and never used").toEqual([]);
      await context.close();
    }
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

// Who is signed in is known only after the console's own frame has shown that it waits, too.
for (const [session, wait] of Object.entries({ "at once": 0, "late, as on a slow line": 900 }))
  test(`the sidebar and the shell's notices come also while a page waits for an answer that never comes, and nobody touches it: the session known ${session}`, async ({
    browser,
    answers,
  }) => {
    const context = await browser.newContext();
    const tab = await context.newPage();
    await served(tab, answers);
    await context.route(/\/orgs\/org_northwind\/credentials/, () => {});
    await context.route(/\/auth\/session$/, async (route) => {
      await new Promise((resolve) => setTimeout(resolve, wait));
      await route.fallback();
    });
    const notices = tab.waitForResponse((response) => response.url().endsWith(late.listeners), { timeout: 15_000 });
    await tab.goto(`${ORIGIN}/orgs/org_northwind/providers`);
    await expect(tab.getByRole("navigation", { name: "Console" })).toBeVisible();
    await expect(tab.getByRole("heading", { level: 1, name: "Providers" })).toBeVisible();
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
