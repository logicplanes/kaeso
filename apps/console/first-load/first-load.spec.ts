import { fileURLToPath } from "node:url";
import { expect, test as base, type Browser, type Request } from "@playwright/test";
import { createServer } from "vite";
import { inPage } from "./browser.js";
import { file, frames, lazyFiles } from "./build";
import { PAGES, type Page } from "./pages";

const ORIGIN = "http://localhost:4999";
const root = fileURLToPath(new URL("..", import.meta.url));

// The moments a frame's file can arrive in, in steps of React's scheduler after the console asked for it. The one that once
// emptied the console is 4, when the first answer moves the router on; the others are here for the next version of either.
const STEPS = [0, 1, 2, 3, 4, 5, 6, 7];

// src/test/first-load.ts, which this project's TypeScript settings can't read.
interface Answers {
  serve: (origin: string, signedIn: boolean) => void;
  answer: (url: string, method: string, body: string | null) => Promise<{ status: number; headers: Record<string, string>; body: string }>;
  missing: () => string[];
}

// The fixtures are the unit tests' own, so Vite reads them as it does there.
const test = base.extend<object, { answers: Answers }>({
  answers: [
    // Playwright reads the fixtures a fixture needs from this pattern.
    // eslint-disable-next-line no-empty-pattern
    async ({}, use) => {
      const server = await createServer({
        root,
        configFile: false,
        logLevel: "error",
        appType: "custom",
        server: { middlewareMode: true, hmr: false, ws: false, watch: null },
        optimizeDeps: { noDiscovery: true },
        resolve: { alias: { "~": `${root}src` } },
      });
      await use((await server.ssrLoadModule("/src/test/first-load.ts")) as Answers);
      await server.close();
    },
    { scope: "worker" },
  ],
});

interface Load {
  /** The frame whose file arrives at a step of its own. */
  frame?: { file: string; step: number };
  /** The file that arrives after all others. */
  last?: string;
}

/** Opens a page in a browser that has never seen the console, and says what went wrong on the way. */
async function load(browser: Browser, answers: Answers, page: Page, { frame, last }: Load = {}) {
  const signedIn = page.path !== "/sign-in";
  answers.serve(ORIGIN + page.path, signedIn);
  const context = await browser.newContext();
  const tab = await context.newPage();
  const problems: string[] = [];
  const files: string[] = [];
  let open = 0;
  const waiting = new Set<string>();
  let moved = Date.now();
  tab.on("pageerror", (error) => problems.push(`threw "${error.message}"`));
  await tab.addInitScript(inPage, { frame: frame?.file, step: frame?.step });
  const track = (request: Request, begins: boolean) => {
    moved = Date.now();
    const address = request.url().slice(ORIGIN.length);
    if (begins) waiting.add(address);
    else waiting.delete(address);
  };
  tab.on("request", (request) => track(request, true));
  tab.on("requestfinished", (request) => track(request, false));
  tab.on("requestfailed", (request) => track(request, false));
  await context.route("**/*", async (route) => {
    const request = route.request();
    const { pathname, origin } = new URL(request.url());
    if (origin !== ORIGIN) return route.abort();
    if (pathname.startsWith("/platform/")) {
      return route.fulfill(await answers.answer(request.url(), request.method(), request.postData())).catch(() => {});
    }
    files.push(pathname);
    if (pathname === last) for (let quiet = 0; quiet < 5; quiet = open ? 0 : quiet + 1) await new Promise((resolve) => setTimeout(resolve, 40));
    else open++;
    const { contentType, body } = file(pathname);
    const waits = pathname === frame?.file ? "await window.frameArrives();\n" : "";
    await route.fulfill({ contentType, body: waits ? waits + body.toString("utf8") : body }).catch(() => {});
    if (pathname !== last) open--;
  });
  await tab.goto(ORIGIN + page.path, { waitUntil: "commit" });
  // The frame has the page's title already, and the sidebar the project's name, so only a text of the content counts.
  const content = tab
    .locator(signedIn ? "main" : "body")
    .getByText(page.shows)
    .first();
  while (!problems.length && !(await content.isVisible())) {
    // A page that still loads may take its time, as on a busy machine; one that stands still has ended without its content.
    if (Date.now() - moved > 10_000) {
      const main = tab.locator((await tab.locator("main").count()) ? "main" : "body");
      problems.push(
        `never showed "${page.shows}", only: ${(await main.innerText()).slice(0, 400) || "nothing"}; still waiting for ${[...waiting].join(", ") || "nothing"}`,
      );
    }
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  const missing = answers.missing();
  if (missing.length) problems.push(`asked for what src/test/first-load.ts doesn't answer: ${missing.join(", ")}`);
  await context.close();
  return { problems, files };
}

for (const [index, page] of PAGES.entries()) {
  for (const frame of frames)
    for (const step of STEPS)
      test(`${page.name}: the file of ${frame.name} arrives ${step} steps after it was asked for`, async ({ browser, answers }) => {
        expect((await load(browser, answers, page, { frame: { file: frame.file, step } })).problems).toEqual([]);
      });

  test(`${page.name}: each lazy file arrives last`, async ({ browser, answers, browserName }) => {
    test.skip(browserName !== "chromium", "The order of files means the same to every browser.");
    const { problems, files } = await load(browser, answers, page);
    expect(problems, "with every file in time").toEqual([]);
    const lazy = new Set(files.filter((path) => lazyFiles.has(path)));
    expect(lazy.size).toBeGreaterThan(3);
    // A file that several pages share comes last on the first of them.
    for (const before of PAGES.slice(0, index)) for (const path of (await load(browser, answers, before)).files) lazy.delete(path);
    // As long for each load as a test of a single one has.
    test.setTimeout(test.info().timeout * (lazy.size + index + 1));
    for (const last of lazy) expect((await load(browser, answers, page, { last })).problems, `${last} after all others`).toEqual([]);
  });
}
