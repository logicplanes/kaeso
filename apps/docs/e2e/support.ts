import { test as base, expect, type Page } from "@playwright/test";

// A page arrives rendered, before React takes it over. A test acts once React has, as a reader's click on a button only
// does something from then on; links work before, as plain links.
const takenOver = () => {
  const heading = document.querySelector("#root h1");
  return heading !== null && Object.keys(heading).some((key) => key.startsWith("__reactFiber"));
};

function waitForReact(page: Page, javaScriptEnabled: boolean) {
  const goto = page.goto.bind(page);
  const reload = page.reload.bind(page);
  const settle = async <T>(response: T, waitUntil: string | undefined) => {
    if (javaScriptEnabled && waitUntil !== "commit") await page.waitForFunction(takenOver);
    return response;
  };
  page.goto = async (url, options) => settle(await goto(url, options), options?.waitUntil);
  page.reload = async (options) => settle(await reload(options), options?.waitUntil);
}

export const test = base.extend<{ browserErrors: string[] }>({
  page: async ({ page, javaScriptEnabled }, use) => {
    waitForReact(page, javaScriptEnabled);
    await use(page);
  },
  browserErrors: [
    async ({ page }, use) => {
      const errors: string[] = [];
      page.on("console", (m) => {
        if (m.type() === "error") errors.push(`console: ${m.text()}`);
      });
      page.on("pageerror", (e) => errors.push(`exception: ${e.message}`));
      await use(errors);
      expect(errors, "the browser reported errors").toEqual([]);
    },
    { auto: true },
  ],
});

export { expect };
