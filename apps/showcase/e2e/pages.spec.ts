import { expect, test } from "@playwright/test";
import { componentPages, movedPages, open } from "./support";
import families from "../src/lib/families.json" with { type: "json" };

test("the menu lists every component once, under its family", async ({ page }) => {
  await open(page, "/components/segmented");
  const nav = page.getByRole("navigation", { name: "Documentation" });
  const links = await nav.locator('a[href^="/components/"]').evaluateAll((els) => els.map((el) => el.getAttribute("href")));
  expect([...links].sort()).toEqual([...componentPages].sort());
  for (const family of families) await expect(nav.getByText(family, { exact: true })).toBeAttached();
  for (const path of movedPages) await expect(nav.locator(`a[href="${path}"]`)).toHaveCount(0);
});

test("a component's page shows its kinds, its states and when another fits better before its properties", async ({ page }) => {
  await open(page, "/components/segmented");
  expect(
    await page
      .locator("main h2[id]")
      .allTextContents()
      .then((all) => all.map((x) => x.trim())),
  ).toEqual(["Kinds", "States", "When to use another", "Examples", "Import", "Props"]);
  const kinds = page.locator("section").filter({ has: page.locator("#kinds") });
  await expect(kinds.getByRole("listitem")).toHaveCount(4);
  await expect(kinds.getByRole("radiogroup").first()).toBeVisible();
  await page.getByRole("link", { name: "Select", exact: true }).last().click();
  await expect(page).toHaveURL(/\/components\/select$/);
});

test("the cells of a page's kinds fill every row, wide and on a phone", async ({ page }) => {
  for (const width of [1440, 768, 390]) {
    await page.setViewportSize({ width, height: 900 });
    await open(page, "/components/segmented");
    const list = page
      .locator("section")
      .filter({ has: page.locator("#kinds") })
      .getByRole("list");
    const { cells, box } = await list.evaluate((ul) => ({
      box: ul.getBoundingClientRect().toJSON() as DOMRect,
      cells: [...ul.children].map((li) => li.getBoundingClientRect().toJSON() as DOMRect),
    }));
    const ends = new Map<number, number>();
    for (const c of cells) ends.set(Math.round(c.top), Math.max(ends.get(Math.round(c.top)) ?? 0, c.right));
    for (const end of ends.values()) expect(end, `at ${width}`).toBeCloseTo(box.right, 0);
  }
});

test("an address that moved says in a sentence what became of it and leads on, in the page's language", async ({ page, request }) => {
  expect(movedPages.length).toBeGreaterThan(20);
  for (const lang of ["", "/de", "/zh-CN"])
    for (const path of movedPages) {
      const html = await (await request.get(`${lang}${path}`)).text();
      const target = /<meta http-equiv="refresh" content="0; url=([^"]+)">/.exec(html)?.[1];
      expect(target, path).toMatch(new RegExp(`^${lang}(/components/|/?$)`));
      expect((await request.get(target!)).ok(), `${path} leads to ${target}`).toBe(true);
      expect(movedPages).not.toContain(target!.slice(lang.length));
      expect(html).toContain('<meta name="robots" content="noindex">');
    }
  await page.goto("/de/components/button-group");
  await expect(page).toHaveURL(/\/de\/components\/segmented$/);
  await expect(page.getByRole("heading", { level: 1, name: "Segmented" })).toBeVisible();
});

test("the search finds a component that moved by its name, where it leads", async ({ page }) => {
  await open(page, "/installation");
  await page.keyboard.press("ControlOrMeta+k");
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox").fill("ButtonGroup");
  await expect(dialog.getByRole("option").first()).toHaveText(/^Segmented/);
  for (const words of ["ScrollArea", "sr-only"]) {
    await dialog.getByRole("combobox").fill(words);
    await expect(dialog.getByRole("option").first()).toHaveText(/^Overview/);
  }
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  for (const [button, what] of [
    ["Open navigation", "navigation"],
    ["Search", "search"],
  ] as const)
    test(`a tap on the bar before the page is awake still opens the ${what}`, async ({ page }) => {
      let wake!: () => void;
      const awake = new Promise<void>((resolve) => (wake = resolve));
      await page.route(/\/DocsSidebar\.[\w-]+\.js$/, async (route) => {
        await awake;
        await route.continue();
      });
      await page.goto("/components/button");
      const bar = page.getByRole("banner").getByRole("button", { name: button });
      await expect.poll(() => bar.evaluate((el) => Boolean((el as HTMLButtonElement).onclick))).toBe(true);
      await bar.tap();
      await expect(page.getByRole("dialog")).toHaveCount(0);
      wake();
      await expect(page.getByRole("dialog")).toBeVisible();
    });
});
