import { expect, test, type Page } from "@playwright/test";
import { open } from "./support";

const contents = (page: Page) => page.getByRole("navigation", { name: "On this page" }).filter({ visible: true }).first();
const panelTop = (page: Page) => page.locator("#k-panel").evaluate((el) => el.scrollTop);

for (const path of ["/theming", "/installation", "/components/separator"])
  test(`the heading one presses is the one marked, on ${path}`, async ({ page }) => {
    await open(page, path);
    const links = contents(page).getByRole("link");
    for (const link of await links.all()) {
      await link.click();
      await expect(link).toHaveAttribute("aria-current", "location");
      await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
      await expect(contents(page).locator("[aria-current]")).toHaveText([(await link.textContent())!]);
    }
  });

test("reading on takes the mark along, and only the heading being read has a fill", async ({ page }) => {
  await open(page, "/theming");
  const links = contents(page).getByRole("link");
  const marked = contents(page).locator("[aria-current]");
  await expect(marked).toHaveText([(await links.first().textContent())!]);
  await page.locator("#k-panel").evaluate((el) => el.scrollTo({ top: el.scrollHeight, behavior: "instant" }));
  await expect(marked).toHaveText([(await links.last().textContent())!]);
  await expect(links.last()).not.toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  await expect(links.first()).toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
});

test("the wheel over the contents scrolls the page", async ({ page }) => {
  await open(page, "/theming");
  await contents(page).getByRole("link").first().hover();
  await page.mouse.wheel(0, 200);
  await expect.poll(() => panelTop(page)).toBeGreaterThan(100);
});

test("a list with more headings than room fades where it goes on, and shows the one being read whole", async ({ page }) => {
  await open(page, "/components/table-of-contents/states");
  const nav = page.getByRole("navigation", { name: "On this page" }).filter({ has: page.getByRole("link", { name: "Webhooks" }) }).first();
  const list = nav.getByRole("list");
  expect(await list.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
  expect(await list.evaluate((el) => getComputedStyle(el).getPropertyValue("--scroll-area-overflow-y-end"))).toMatch(/px$/);
  const [box, row] = [(await list.boundingBox())!, (await nav.locator("[aria-current]").boundingBox())!];
  expect(row.y + row.height).toBeLessThanOrEqual(box.y + box.height - 16);
});
