import { expect, type Browser, type Page, type Route } from "@playwright/test";
import { ORIGIN, served, test, type Answers } from "./answers";
import { late } from "./build";

const PROJECT = "/orgs/org_northwind/projects/proj_checkout";

/** Opens the overview of a project that has had no request yet; `example` answers for the file of its example. */
async function fresh(browser: Browser, answers: Answers, example: (route: Route) => Promise<void>) {
  const context = await browser.newContext({ reducedMotion: "reduce" });
  const tab = await context.newPage();
  await served(tab, answers);
  await context.route(/\/proj_checkout\/(overview|usage\/span)(\?|$)/, async (route) => {
    const { body, ...answer } = await answers.answer(route.request().url(), "GET", null);
    const given = JSON.parse(body) as { today?: { so_far: Record<string, unknown> }; needs?: { data: unknown[] } };
    if (given.today) given.today.so_far.requests = 0;
    if (given.needs) given.needs.data = [];
    await route.fulfill({ ...answer, body: JSON.stringify(given.today ? given : { first_day: null, last_day: null }) });
  });
  await context.route((url) => url.pathname === late["first-example"], example);
  // The height of the board's step in every frame in which it stands, each once.
  await tab.addInitScript({
    content: `window.heights = []; (function look() {
      const step = [...document.querySelectorAll("main .today-board > section")].find((s) => s.textContent.includes("Send the first request"));
      const height = step && Math.round(step.getBoundingClientRect().height) + (step.querySelector("pre") ? " with" : " without") + " its example";
      if (height && heights.at(-1) !== height) heights.push(height);
      requestAnimationFrame(look);
    })()`,
  });
  await tab.goto(ORIGIN + PROJECT);
  return tab;
}

const example = (tab: Page) => tab.locator("main pre").filter({ hasText: "KAESO_API_KEY" });

test("a project's first request comes with its example in one piece, whose code is asked for once", async ({ browser, answers }) => {
  let asked = 0;
  const tab = await fresh(browser, answers, async (route) => {
    asked++;
    await new Promise((resolve) => setTimeout(resolve, 700));
    await route.fallback();
  });
  await expect(example(tab)).toBeVisible({ timeout: 20_000 });
  await tab.waitForLoadState("networkidle");
  expect(await tab.evaluate("heights"), "the step's heights, frame by frame").toEqual([expect.stringContaining(" with its example")]);
  expect(asked).toBe(1);
  await tab.context().close();
});

test("a first request whose example can't be had says so in its place, and has it once it can", async ({ browser, answers }) => {
  let gone = true;
  const tab = await fresh(browser, answers, (route) => (gone ? route.fulfill({ status: 404, body: "" }) : route.fallback()));
  const main = tab.locator("main");
  await expect(main.getByRole("alert").filter({ hasText: "Part of the console couldn't load" })).toBeVisible({ timeout: 20_000 });
  await expect(main.getByRole("link", { name: "Open playground" })).toBeVisible();
  gone = false;
  await main.getByRole("button", { name: "Try again" }).click();
  await expect(example(tab)).toBeVisible();
  await expect(main.getByRole("alert")).toHaveCount(0);
  await tab.context().close();
});
