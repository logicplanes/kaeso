import { expect, type Browser, type Page } from "@playwright/test";
import { ORIGIN, served, test, type Answers } from "./answers";

const KEYS = "/orgs/org_northwind/projects/proj_checkout/keys";

/** Reads on in the list, follows a link beside it and goes back the moment the next page stands there. */
const AWAY_AND_BACK = `(async () => {
  const body = () => document.querySelector("main [data-frame-body]");
  const frame = () => new Promise((drawn) => requestAnimationFrame(drawn));
  const first = body();
  first.scrollTop = 900;
  await frame();
  [...document.querySelectorAll("nav a")].find((link) => link.pathname.endsWith("/members")).click();
  while (!body() || body() === first) await frame();
  const left = location.pathname;
  history.back();
  return left;
})()`;

/** The list of keys, with the files of one name on their way until `release` is called. */
async function open(browser: Browser, answers: Answers, late: string) {
  const context = await browser.newContext({ reducedMotion: "reduce" });
  const tab = await context.newPage();
  await served(tab, answers);
  let release = () => {};
  const held = new Promise<void>((resolve) => (release = resolve));
  await tab.route(late, async (route) => {
    await held;
    await route.fallback();
  });
  await tab.goto(ORIGIN + KEYS);
  await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeVisible();
  return { tab, release };
}

/** How far the page people see is scrolled: one being left stays in the document, hidden, until the next has loaded. */
const place = (tab: Page) =>
  tab.evaluate<number>(`[...document.querySelectorAll("main [data-frame-body]")].find((body) => body.checkVisibility())?.scrollTop ?? -1`);

test("a page left right after it came is found again where it stood", async ({ browser, answers }) => {
  // What takes the place again comes late here, as on a slow line: after the page has been left, and after the way back.
  const { tab, release } = await open(browser, answers, "**/assets/listeners-*.js");
  expect(await tab.evaluate(AWAY_AND_BACK)).toMatch(/\/members$/);
  await expect(tab).toHaveURL(ORIGIN + KEYS);
  await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeAttached();
  release();
  await expect.poll(() => place(tab)).toBe(900);
  await tab.context().close();
});

test("a page keeps its place while the next one still loads, whether people go back or on to a third", async ({ browser, answers }) => {
  const { tab, release } = await open(browser, answers, "**/assets/members-*.js");
  const nav = tab.getByRole("navigation").getByRole("link");
  const toMembers = async () => {
    await nav.filter({ hasText: /^Members$/ }).click();
    // The shape of its page stands there, at its top.
    await expect.poll(() => place(tab)).toBe(0);
  };
  await tab.evaluate(`document.querySelector("main [data-frame-body]").scrollTop = 900`);
  await toMembers();
  await tab.goBack();
  await expect.poll(() => place(tab)).toBe(900);
  await toMembers();
  await nav.filter({ hasText: /^Limits$/ }).click();
  await expect(tab.getByRole("heading", { level: 1, name: "Limits" })).toBeVisible();
  await tab.evaluate("history.go(-2)");
  await expect(tab.getByRole("gridcell", { name: /checkout-web/ }).first()).toBeAttached();
  await expect.poll(() => place(tab)).toBe(900);
  release();
  await tab.context().close();
});
