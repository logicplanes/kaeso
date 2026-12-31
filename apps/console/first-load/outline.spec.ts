import { expect, type BrowserContextOptions, type Page } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";
import { frames } from "./build";

const org = "/orgs/org_northwind";
const project = `${org}/projects/proj_checkout`;
const WINDOWS: Record<string, { options: BrowserContextOptions; stored?: Record<string, unknown> }> = {
  phone: { options: { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true } },
  tablet: { options: { viewport: { width: 820, height: 1100 }, hasTouch: true } },
  desktop: { options: { viewport: { width: 1440, height: 900 } } },
  "desktop with a wide panel": { options: { viewport: { width: 1440, height: 900 } }, stored: { "kaeso:sidebar:width": 270 } },
  "desktop without the panel": { options: { viewport: { width: 1440, height: 900 } }, stored: { "kaeso:sidebar:collapsed": true } },
};

/** Holds a file back until it is let go. */
async function heldBack(tab: Page, file: RegExp | string): Promise<() => void> {
  let arrive = () => {};
  const arrived = new Promise<void>((resolve) => (arrive = resolve));
  await tab.route(file, async (route) => {
    await arrived;
    await route.fallback();
  });
  return arrive;
}

const dial = (tab: Page, inside: string) => tab.locator(`${inside} .today-dial`).boundingBox();

for (const [whose, path, remembered] of [
  ["a project's", project, {}],
  ["an organization's", org, { "release-banner": 1 }],
] as const)
  test(`${whose} overview is outlined as its board at once, whose dial stands where the page's own will`, async ({ browser, answers, browserName }) => {
    test.skip(browserName === "webkit" && path === org, "Playwright's WebKit has forgotten at the next load what a page stored.");
    for (const [where, { options, stored }] of Object.entries(WINDOWS)) {
      const context = await browser.newContext({ reducedMotion: "reduce", ...options });
      const tab = await context.newPage();
      await served(tab, answers);
      for (const [what, value] of Object.entries({ ...stored, ...remembered }))
        await tab.addInitScript(([key, kept]) => localStorage.setItem(key, kept), [`kaeso:${what}`, JSON.stringify(value)] as const);
      const arrive = await heldBack(tab, /\/assets\/index-[\w-]+\.js$/);
      await tab.goto(ORIGIN + path, { waitUntil: "commit" });
      await expect(tab.locator("#boot .today-dial"), where).toBeVisible();
      const outlined = await dial(tab, "#boot");
      arrive();
      await expect(tab.getByRole("heading", { level: 1, name: "Overview" })).toBeVisible();
      await expect(tab.locator("#boot")).toHaveCount(0);
      await expect(tab.locator("main .today-dial"), where).toBeVisible();
      const { height = 0, ...place } = outlined ?? {};
      await expect.poll(() => dial(tab, "main"), { message: where }).toMatchObject(place);
      // The words in the rows below take a pixel or two of its height.
      expect(Math.abs(((await dial(tab, "main"))?.height ?? 0) - height), where).toBeLessThan(8);
      expect(await tab.evaluate("document.documentElement.getAttribute('style') || ''"), where).not.toContain("--boot");
      await context.close();
    }
  });

test("the page stays where it is on a phone while the code of its outline is still on its way", async ({ browser, answers }) => {
  const context = await browser.newContext(WINDOWS["phone"]?.options);
  const tab = await context.newPage();
  await served(tab, answers);
  const outline = frames.find(({ name }) => name === "page-pending")?.file ?? "";
  const outlined = await heldBack(tab, `**${outline}`);
  const answer = await heldBack(tab, /\/overview(\?|$)|\/whats-new(\?|$)/);
  await tab.goto(ORIGIN + project, { waitUntil: "commit" });
  // The console stands without its page; nothing tells it from the outline, which lies over it.
  const main = tab.locator("main");
  await expect(main).toBeAttached();
  await expect(tab.locator("#boot")).toBeVisible();
  expect((await main.boundingBox())?.y).toBe(0);
  outlined();
  await expect(tab.getByRole("heading", { level: 1, name: "Overview" })).toBeVisible();
  expect((await main.boundingBox())?.y).toBe(0);
  answer();
  await expect(tab.locator("main .today-dial text").first()).toBeVisible();
  await context.close();
});

test("a list's first outline has the rows that stand there until the list is in", async ({ browser, answers }) => {
  for (const where of ["phone", "tablet", "desktop"]) {
    const context = await browser.newContext({ reducedMotion: "reduce", ...WINDOWS[where]?.options });
    const tab = await context.newPage();
    await served(tab, answers);
    const arrive = await heldBack(tab, /\/assets\/index-[\w-]+\.js$/);
    await heldBack(tab, /\/platform\/.*\/limits(\?|$)/);
    const bars = (inside: string) =>
      tab.evaluate<number[][]>(`[...document.querySelectorAll("${inside} .animate-skeleton")].filter((bar) => bar.closest(".row-rule")).map((bar) => {
        const { x, y, width, height } = bar.getBoundingClientRect();
        return [x, y, width, height].map(Math.round);
      })`);
    await tab.goto(`${ORIGIN}${project}/limits`, { waitUntil: "commit" });
    await expect(tab.locator("#boot .boot-rows"), where).toBeVisible();
    const outlined = await bars("#boot");
    expect(outlined).toHaveLength(18);
    arrive();
    await expect(tab.getByRole("heading", { level: 1, name: "Limits" })).toBeVisible();
    await expect.poll(() => bars("main"), { message: where }).toEqual(outlined);
    await context.close();
  }
});
