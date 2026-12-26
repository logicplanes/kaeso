import { expect, type Browser, type Page } from "@playwright/test";
import { ORIGIN, test, type Answers } from "./answers";
import { file, late, shell } from "./build";

const PATH = "/orgs/org_northwind/projects/proj_checkout/logs";
const SHOWS = "gpt-5.4-mini";
const ELSEWHERE = "http://elsewhere.example/";
// Data the suite has no answer for, and a viewport key WebKit doesn't know.
const NOT_OURS = /^Failed to load resource|interactive-widget/;

/** Opens the console with one of its files on its way for as long as the test wants, or gone from the server. */
async function open(browser: Browser, answers: Answers, { path = PATH, waitsFor, gone }: { path?: string; waitsFor?: string; gone?: string }) {
  answers.serve(ORIGIN + path, true);
  const context = await browser.newContext();
  const tab = await context.newPage();
  const consoles: number[] = [];
  const missed: number[] = [];
  const errors: string[] = [];
  tab.on("pageerror", (error) => errors.push(error.message));
  tab.on("console", (message) => message.type() === "error" && !NOT_OURS.test(message.text()) && errors.push(message.text()));
  let arrives = () => {};
  const arrived = new Promise<void>((resolve) => (arrives = resolve));
  let asked = () => {};
  const isAsked = new Promise<void>((resolve) => (asked = resolve));
  await context.route("**/*", async (route) => {
    const request = route.request();
    const { pathname, origin } = new URL(request.url());
    if (origin === new URL(ELSEWHERE).origin) {
      // Without content, as a download is for the page: the browser stays where it is.
      return route.fulfill(pathname === "/nothing" ? { status: 204 } : { contentType: "text/html", body: "<h1>Elsewhere</h1>" });
    }
    if (origin !== ORIGIN) return route.abort();
    if (request.isNavigationRequest()) consoles.push(Date.now());
    if (pathname.startsWith("/platform/")) return route.fulfill(await answers.answer(request.url(), request.method(), request.postData())).catch(() => {});
    if (pathname === gone) {
      missed.push(Date.now());
      return route.fulfill({ status: 404, contentType: "text/plain", body: "" }).catch(() => {});
    }
    if (pathname === waitsFor && request.method() === "GET") {
      asked();
      await arrived;
    }
    const { contentType, body } = file(pathname);
    await route.fulfill({ contentType, body }).catch(() => {});
  });
  await tab.goto(ELSEWHERE);
  await tab.goto(ORIGIN + path, { waitUntil: "commit" });
  if (waitsFor) {
    await isAsked;
    // The frame that stands in for the page comes from the console's own code, which has asked for the rest by then.
    await expect(tab.locator("body *").first()).toBeAttached();
    await tab.waitForTimeout(500);
  }
  return { tab, arrives, errors, /** When the browser asked for the console's page. */ consoles, /** When it asked for the file that is gone. */ missed };
}

interface Link {
  href: string;
  click(): void;
}

/** Puts a link into the page and presses it there, in one go: a search for an element first would press later. */
const press = (tab: Page, href: string) =>
  tab.evaluate((to) => {
    const { document } = globalThis as unknown as { document: { createElement(name: "a"): Link; body: { append(link: Link): void } } };
    const link = document.createElement("a");
    link.href = to;
    document.body.append(link);
    link.click();
  }, href);

const WAYS: Record<string, (tab: Page) => Promise<unknown>> = {
  "a link": (tab) => press(tab, ELSEWHERE),
  Back: (tab) => tab.evaluate("history.back()"),
  // It fails when another page takes its place, which the test then sees.
  "a typed address": (tab) => tab.goto(ELSEWHERE).catch(() => {}),
};
const ON_THEIR_WAY = { "the console's frame": shell.own, "a file the frame imports": shell.imported };

// WebKit cancels what a page still loads as soon as someone leaves it, and the router's reload for a file that can't be
// loaded once took the place of the page they were going to.
for (const [what, waitsFor] of Object.entries(ON_THEIR_WAY)) {
  for (const [way, leave] of Object.entries(WAYS))
    test(`${way} leads away while ${what} is still on its way`, async ({ browser, answers }) => {
      const { tab, consoles } = await open(browser, answers, { waitsFor });
      await leave(tab);
      await expect(tab.getByRole("heading", { name: "Elsewhere" })).toBeVisible();
      expect(consoles).toHaveLength(1);
      await tab.context().close();
    });

  test(`after a link that leads nowhere, such as a download, the page comes although ${what} was still on its way`, async ({ browser, answers }) => {
    const { tab, arrives } = await open(browser, answers, { waitsFor });
    await Promise.all([tab.waitForResponse(`${ELSEWHERE}nothing`), press(tab, `${ELSEWHERE}nothing`)]);
    arrives();
    await expect(tab.locator("main").getByText(SHOWS).first()).toBeVisible({ timeout: 20_000 });
    await tab.context().close();
  });
}

// What the page shows or does only with the part.
const PARTS: Record<"release-banner" | "listeners", (tab: Page) => Promise<unknown>> = {
  "release-banner": (tab) => expect(tab.locator("main").getByText("Running now")).toBeVisible(),
  // A key pressed before they are there is lost.
  listeners: (tab) =>
    expect(async () => {
      await tab.keyboard.press("?");
      await expect(tab.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeVisible({ timeout: 1_000 });
    }).toPass({ timeout: 10_000 }),
};

for (const part of ["release-banner", "listeners"] as const)
  test(`after a link that leads nowhere, the page has its part "${part}", which was still on its way, and doesn't say that one is missing`, async ({
    browser,
    answers,
  }) => {
    const { tab, arrives } = await open(browser, answers, { path: "/orgs/org_northwind", waitsFor: late[part] });
    await expect(tab.getByRole("heading", { level: 1, name: "Overview" })).toBeVisible();
    await Promise.all([tab.waitForResponse(`${ELSEWHERE}nothing`), press(tab, `${ELSEWHERE}nothing`)]);
    // Long enough for a failure to show; nothing in the page says that one didn't come.
    await tab.waitForTimeout(500);
    arrives();
    await PARTS[part](tab);
    await expect(tab.getByText("Part of the console couldn't load")).toHaveCount(0);
    await tab.context().close();
  });

// What it cancels is no failure: in the log it would look like one of the console's.
for (const [part, path] of [
  ["release-banner", "/orgs/org_northwind"],
  ["listeners", "/orgs/org_northwind"],
  ["palette-ui", "/orgs/org_northwind"],
  ["toast", "/orgs/org_northwind"],
  ["route-prefetch", PATH.replace("logs", "analytics")],
  ["allowed-networks", PATH.replace("logs", "settings")],
] as const)
  test(`whoever leaves while the page's part "${part}" is still on its way leaves no error in the log`, async ({ browser, answers }) => {
    const { tab, errors } = await open(browser, answers, { path, waitsFor: late[part] });
    await press(tab, ELSEWHERE);
    await expect(tab.getByRole("heading", { name: "Elsewhere" })).toBeVisible();
    expect(errors).toEqual([]);
    await tab.context().close();
  });

test("a file that is gone, as after an update, reloads the console once, and at once", async ({ browser, answers }) => {
  const { tab, consoles, missed } = await open(browser, answers, { gone: shell.own });
  await expect.poll(() => consoles.length, { timeout: 20_000 }).toBe(2);
  // It waits five seconds only for a file that is still there.
  expect((consoles[1] ?? Infinity) - (missed[0] ?? 0)).toBeLessThan(4_000);
  await expect(tab.getByRole("button", { name: /Retry/ }).first()).toBeVisible();
  expect(consoles).toHaveLength(2);
  await tab.context().close();
});
