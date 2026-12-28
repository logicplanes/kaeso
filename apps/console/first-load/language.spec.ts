import { expect, type Browser, type Page, type Route } from "@playwright/test";
import { ORIGIN, served, test, type Answers } from "./answers";
import { catalogs } from "./build";

const org = "/orgs/org_northwind";
const page = (name: string) => `src/routes/_app/orgs/$org/${name}.tsx`;

// On a busy machine a browser takes its time for a page.
const BUSY = { timeout: 15_000 };

// The same words name a page in the sidebar and above its content, so the two have to agree in every frame.
const WORDS = {
  en: { analytics: "Analytics", providers: "Providers", servers: "MCP servers" },
  de: { analytics: "Analysen", providers: "Anbieter", servers: "MCP-Server" },
  "zh-CN": { analytics: "分析", providers: "服务商", servers: "MCP 服务器" },
};

// Kept in the page: every pair of languages that stood in one frame, the sidebar's and the heading's.
const watch = `
  window.pairs = [];
  const words = ${JSON.stringify(WORDS)};
  const look = () => {
    const links = [...document.querySelectorAll("a")].map((a) => a.textContent.trim());
    const heading = document.querySelector("h1")?.textContent;
    const of = (is) => Object.keys(words).find((language) => is(words[language]));
    const pair = [of((w) => links.includes(w.analytics)), of((w) => heading === w.providers || heading === w.servers)].join(" ");
    if (!pair.startsWith(" ") && !pair.endsWith(" ") && window.pairs.at(-1) !== pair) window.pairs.push(pair);
    requestAnimationFrame(look);
  };
  look();`;

interface Visit {
  locale: "de" | "zh-CN";
  /** Whether this browser has been in the account's language before; `open`: it stands in English, and the account follows the browser. */
  known: boolean | "open";
  files?: Record<string, (route: Route) => Promise<void>>;
}

const heading = (tab: Page, name: string) => tab.getByRole("heading", { level: 1, name, exact: true });

async function visit(browser: Browser, answers: Answers, { locale, known, files = {} }: Visit): Promise<Page> {
  const context = await browser.newContext({ reducedMotion: "reduce", viewport: { width: 1280, height: 800 } });
  const tab = await context.newPage();
  await tab.addInitScript({ content: watch });
  await served(tab, answers);
  await context.route(/\/auth\/session(\?|$)/, async (route) => {
    const answer = await answers.answer(route.request().url(), "GET", null);
    await route.fulfill({ ...answer, body: JSON.stringify({ ...(JSON.parse(answer.body) as object), locale: known === "open" ? "auto" : locale }) });
  });
  const late = async () => {
    for (const [file, run] of Object.entries(files)) await context.route(`${ORIGIN}/${file}`, run);
  };
  if (!known) await late();
  // A file held back holds the page's `load` back too, in WebKit.
  await tab.goto(`${ORIGIN}${org}/providers`, { waitUntil: known ? "load" : "commit" });
  if (known === true) {
    // The console itself keeps the language: WebKit now and then loses what a script stores in a new browser's first document.
    await expect(heading(tab, WORDS[locale].providers)).toBeVisible(BUSY);
    await late();
    await tab.reload({ waitUntil: "commit" });
  }
  return tab;
}

// The browser's language changes while the console is open.
const changeTo = (tab: Page, locale: string) =>
  tab.evaluate((to) => {
    const page = globalThis as unknown as { navigator: object; dispatchEvent(event: Event): boolean };
    Object.defineProperty(page.navigator, "languages", { configurable: true, get: () => [to] });
    page.dispatchEvent(new Event("languagechange"));
  }, locale);
const press = (tab: Page, name: string) => tab.locator(`a[href="${org}/${name}"]`).first().click();
// A pair stays in the list, so waiting for the last one lets no wrong one pass.
const pairs = (tab: Page) => tab.evaluate<string[]>("window.pairs");

function gate() {
  let open = () => {};
  const opened = new Promise<void>((resolve) => (open = resolve));
  let ask = () => {};
  const asked = new Promise<void>((resolve) => (ask = resolve));
  const run = async (route: Route) => {
    ask();
    await opened;
    await route.fallback();
  };
  return { open, asked, run };
}

for (const locale of ["de", "zh-CN"] as const) {
  const words = WORDS[locale];
  const { shell, routes } = catalogs[locale];
  const providers = routes[page("providers")] ?? "";
  const servers = routes[page("mcp-servers")] ?? "";

  test.describe(`a page in ${locale}`, () => {
    for (const [name, last] of [
      ["the texts every page needs", shell],
      ["its own texts", providers],
    ] as const)
      for (const known of [true, false])
        test(`waits for ${name} where they arrive last, in a browser ${known ? "that knows the language" : "new to the console"}`, async ({
          browser,
          answers,
        }) => {
          const late = gate();
          const tab = await visit(browser, answers, { locale, known, files: { [last]: late.run } });
          await late.asked;
          await tab.waitForTimeout(500);
          expect(await pairs(tab)).toEqual([]);
          late.open();
          await expect(heading(tab, words.providers)).toBeVisible(BUSY);
          await expect.poll(() => pairs(tab)).toEqual([`${locale} ${locale}`]);
          await tab.context().close();
        });

    for (const [name, last] of [
      ["the texts every page needs", shell],
      ["the texts of the page before it", providers],
    ] as const)
      test(`has its texts where it was opened while the language still waited for ${name}`, async ({ browser, answers }) => {
        const late = gate();
        const tab = await visit(browser, answers, { locale, known: "open" });
        await expect(heading(tab, "Providers")).toBeVisible(BUSY);
        await tab.context().route(`${ORIGIN}/${last}`, late.run);
        await changeTo(tab, locale);
        await late.asked;
        await press(tab, "mcp-servers");
        await tab.waitForTimeout(500);
        late.open();
        await expect(heading(tab, words.servers)).toBeVisible(BUSY);
        await expect.poll(() => pairs(tab)).toEqual(["en en", `${locale} ${locale}`]);
        await tab.context().close();
      });

    test("asks once more for texts that didn't arrive", async ({ browser, answers }) => {
      let asked = 0;
      const once = (route: Route) => (asked++ ? route.fallback() : route.abort());
      const tab = await visit(browser, answers, { locale, known: true, files: { [servers]: once } });
      await expect(heading(tab, words.providers)).toBeVisible(BUSY);
      await press(tab, "mcp-servers");
      await expect(heading(tab, words.servers)).toBeVisible(BUSY);
      await expect.poll(() => pairs(tab)).toEqual([`${locale} ${locale}`]);
      await tab.context().close();
    });

    test("stands in English as a whole while its texts can't be loaded, and the next one in the language again", async ({ browser, answers }) => {
      const tab = await visit(browser, answers, { locale, known: true, files: { [servers]: (route) => route.abort() } });
      await expect(heading(tab, words.providers)).toBeVisible(BUSY);
      await press(tab, "mcp-servers");
      await expect(heading(tab, WORDS.en.servers)).toBeVisible(BUSY);
      await expect(tab.getByRole("link", { name: WORDS.en.analytics }).first()).toBeVisible(BUSY);
      await press(tab, "providers");
      await expect(heading(tab, words.providers)).toBeVisible(BUSY);
      await expect(tab.getByRole("link", { name: words.analytics }).first()).toBeVisible(BUSY);
      expect((await pairs(tab)).filter((pair) => pair !== "en en" && pair !== `${locale} ${locale}`)).toEqual([]);
      await tab.context().close();
    });
  });
}
