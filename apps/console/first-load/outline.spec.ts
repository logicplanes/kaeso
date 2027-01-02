import { readFileSync } from "node:fs";
import { expect, type BrowserContextOptions, type Page } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";
import { frames, pageOf } from "./build";

const org = "/orgs/org_northwind";
const project = `${org}/projects/proj_checkout`;
/** What the app for Mac puts into a page: its marks, its window's measures and its own stylesheet, which the apps people have keep. */
const MAC = `new MutationObserver((_, seen) => {
  const root = document.documentElement;
  if (!root) return;
  seen.disconnect();
  for (const [name, value] of [["", "macos"], ["-rail", ""], ["-beside", ""], ["-card", "always"], ["-sidebar", "solid"]]) root.setAttribute("data-shell" + name, value);
  for (const [name, value] of Object.entries({ titlebar: 52, leading: 196, rail: 52, inset: 8, corner: 18 })) root.style.setProperty("--k-shell-" + name, value + "px");
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(${JSON.stringify(readFileSync(new URL("../../desktop/Kaeso/Web/shell.css", import.meta.url), "utf8"))});
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
}).observe(document, { childList: true });`;

const WINDOWS: Record<string, { options: BrowserContextOptions; stored?: Record<string, unknown>; script?: string }> = {
  phone: { options: { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true } },
  tablet: { options: { viewport: { width: 820, height: 1100 }, hasTouch: true } },
  // Chromium's stand-in for one: like the real one it takes itself for 980px wide until the page's head has said otherwise.
  "tablet held sideways": { options: { viewport: { width: 1180, height: 820 }, hasTouch: true, isMobile: true } },
  desktop: { options: { viewport: { width: 1440, height: 900 } } },
  "app for Mac": { options: { viewport: { width: 1277, height: 832 } }, script: MAC },
  "small window of the app for Mac": { options: { viewport: { width: 900, height: 832 } }, script: MAC },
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
/** Where the board's month begins, and how tall it is. */
const month = async (tab: Page, inside: string) => {
  const { y = 0, height = 0 } = (await tab.locator(`${inside} .today-month`).boundingBox()) ?? {};
  return [y, height];
};

for (const [whose, path, remembered] of [
  ["a project's", project, {}],
  ["an organization's", org, { "release-banner": 1 }],
] as const)
  test(`${whose} overview is outlined as its board at once, whose dial stands where the page's own will`, async ({ browser, answers, browserName }) => {
    test.skip(browserName === "webkit" && path === org, "Playwright's WebKit has forgotten at the next load what a page stored.");
    for (const [where, { options, stored, script }] of Object.entries(WINDOWS)) {
      const context = await browser.newContext({ reducedMotion: "reduce", ...options });
      const tab = await context.newPage();
      if (script) await tab.addInitScript({ content: script });
      await served(tab, answers);
      for (const [what, value] of Object.entries({ ...stored, ...remembered }))
        await tab.addInitScript(([key, kept]) => localStorage.setItem(key, kept), [`kaeso:${what}`, JSON.stringify(value)] as const);
      const arrive = await heldBack(tab, /\/assets\/index-[\w-]+\.js$/);
      await tab.goto(ORIGIN + path, { waitUntil: "commit" });
      await expect(tab.locator("#boot .today-dial"), where).toBeVisible();
      const outlined = await dial(tab, "#boot");
      const monthly = await month(tab, "#boot");
      arrive();
      await expect(tab.getByRole("heading", { level: 1, name: "Overview" })).toBeVisible();
      await expect(tab.locator("#boot")).toHaveCount(0);
      await expect(tab.locator("main .today-dial"), where).toBeVisible();
      const { height = 0, ...place } = outlined ?? {};
      await expect.poll(() => dial(tab, "main"), { message: where }).toMatchObject(place);
      // The words in the rows below take a pixel or two of its height.
      expect(Math.abs(((await dial(tab, "main"))?.height ?? 0) - height), where).toBeLessThan(8);
      if (where === "phone") expect(await month(tab, "main"), where).toEqual(monthly);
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

test("in the app for Mac the outline stays where it is, and nothing covers the sidebar, while the page is still on its way", async ({ browser, answers }) => {
  for (const where of ["app for Mac", "small window of the app for Mac"]) {
    const { options, script = "" } = WINDOWS[where] ?? {};
    const context = await browser.newContext({ reducedMotion: "reduce", ...options });
    const tab = await context.newPage();
    await tab.addInitScript({ content: script });
    await served(tab, answers);
    const code = await heldBack(tab, /\/assets\/index-[\w-]+\.js$/);
    const outline = await heldBack(tab, `**${frames.find(({ name }) => name === "page-pending")?.file ?? ""}`);
    const page = await heldBack(tab, `**${pageOf(`${project}/keys`)}`);
    await tab.goto(`${ORIGIN}${project}/keys`, { waitUntil: "commit" });
    await expect(tab.locator("#boot .boot-rows"), where).toBeVisible();
    const alone = await bars(tab, "#boot");
    const name = () => tab.locator("#boot .boot-bar > :nth-child(3)").boundingBox();
    const named = await name();
    code();
    await expect(tab.locator("[data-sidebar-rail]"), where).toBeVisible();
    await expect(tab.locator("#boot"), where).toBeVisible();
    expect(await bars(tab, "#boot"), where).toEqual(alone);
    expect(await name(), where).toEqual(named);
    expect(await tab.evaluate(`getComputedStyle(document.querySelector("#boot")).backgroundColor`), where).toBe("rgba(0, 0, 0, 0)");
    outline();
    page();
    await expect(tab.getByRole("heading", { level: 1, name: "API keys" }), where).toBeVisible();
    await expect(tab.locator("#boot"), where).toHaveCount(0);
    await context.close();
  }
});

/** Every bar of a list's page, by where it stands. */
const bars = (tab: Page, inside: string) =>
  tab.evaluate<string[]>(`[...document.querySelectorAll("${inside} .animate-skeleton:not(.boot-bar)")].map((bar) => bar.getBoundingClientRect())
    .filter(({ width }) => width).map(({ x, y, width, height }) => [x, y, width, height].map(Math.round).join(" ")).sort()`);

// Each with how many bars it has beside the sidebar; a phone has those of its tabs too. `row` is the page's first one.
for (const [path, count, row] of [
  [`${project}/keys`, 21, "checkout-web"],
  [`${project}/limits`, 20, "Spend budget"],
  [`${project}/models`, 28, "Claude Sonnet 4.5"],
  [`${project}/members`, 25],
  [`${project}/logs`, 1],
  [`${project}/audit-log`, 1],
  [`${project}/evals`, 18],
  [`${project}/prompts`, 18],
  [`${project}/service-accounts`, 18],
  [`${project}/sources`, 24],
  [`${org}/projects`, 25, "Checkout assistant"],
  [`${org}/providers`, 26],
] as const)
  test(`the first outline of ${path.replace(/.*\//, "")} has what stands there until the list is in, and its rows where the page has them`, async ({
    browser,
    answers,
  }) => {
    for (const where of ["phone", "tablet", "desktop", "app for Mac", "small window of the app for Mac"]) {
      const { options, script } = WINDOWS[where] ?? {};
      const context = await browser.newContext({ reducedMotion: "reduce", ...options });
      const tab = await context.newPage();
      if (script) await tab.addInitScript({ content: script });
      await served(tab, answers);
      const arrive = await heldBack(tab, /\/assets\/index-[\w-]+\.js$/);
      const open = await heldBack(tab, `**${pageOf(path)}`);
      await tab.goto(ORIGIN + path, { waitUntil: "commit" });
      await expect(tab.locator(`#boot .${count > 1 ? "boot-rows" : "boot-filters"}`), where).toBeVisible();
      const outlined = await bars(tab, "#boot");
      expect(outlined, where).toHaveLength(where === "phone" && !/members|log/.test(path) ? count + 3 : count);
      const first = await tab.locator("#boot .row-rule").first().boundingBox();
      arrive();
      await expect(tab.locator("#boot")).toHaveCount(0);
      await expect.poll(() => bars(tab, "main"), { message: where }).toEqual(outlined);
      open();
      // In a window this narrow the filters of the models take two lines.
      if (row && !(/^tablet$|^small/.test(where) && path.endsWith("/models")))
        await expect
          .poll(async () => (await tab.locator("main [role=row]").filter({ hasText: row }).first().boundingBox())?.y, { message: `${where}: ${row}` })
          .toBe(first?.y);
      await context.close();
    }
  });
