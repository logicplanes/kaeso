import { expect, test, type Page, type Route } from "@playwright/test";
import { hydrated, settle } from "./support";

const PEEK_DELAY = 750;
const NAV_SHEET = /\/nav-sheet\.[\w-]+\.js(\?retry=\d+)?$/;

async function isSheetEntry(route: Route) {
  const response = await route.fetch();
  return { response, entry: (await response.text()).startsWith("export{") };
}

async function holdSheet(page: Page) {
  let release!: () => void;
  const arrived = new Promise<void>((resolve) => (release = resolve));
  const asked: string[] = [];
  await page.route(NAV_SHEET, async (route) => {
    const { response, entry } = await isSheetEntry(route);
    if (entry) {
      asked.push(route.request().url());
      await arrived;
    }
    await route.fulfill({ response });
  });
  return { release, asked };
}
const sheet = (page: Page) => page.getByRole("dialog", { name: "Navigation" });

test("the collapsed sidebar never peeks after the pointer left before the sheet's code arrived", async ({ page }) => {
  const held = await holdSheet(page);
  await page.goto("/components/app-frame");
  const frame = page.locator("main [data-app-frame]", { hasText: "How limits work" }).first();
  await frame.scrollIntoViewIfNeeded();
  await hydrated(page);
  await frame.getByRole("button", { name: "Collapse sidebar" }).click();
  const expand = frame.getByRole("button", { name: "Expand sidebar" });
  await expect(expand).toBeVisible();

  await page.clock.install();
  await expand.hover();
  await page.clock.runFor(PEEK_DELAY);
  await page.mouse.move(720, 720);
  await page.clock.resume();
  held.release();
  await settle(page);
  await expect(sheet(page)).toHaveCount(0);

  await expand.hover();
  await expect(sheet(page).getByRole("link", { name: "Request flow" })).toBeVisible();
});
