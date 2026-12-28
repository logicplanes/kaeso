import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { open, settle } from "./support";

const phone = { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true };
const menu = (page: Page) => page.getByRole("dialog", { name: "Navigation" });
const opener = (page: Page) => page.getByRole("banner").getByRole("button", { name: "Open navigation" });
const field = (page: Page) => menu(page).getByRole("searchbox", { name: "Find a component" });
const family = (page: Page, name: string) => menu(page).getByRole("button", { name, exact: true });
const names = (page: Page) => menu(page).locator("[data-site-nav-list] [data-name]");

/** Where the first line drawn in an icon or a wordmark stands, not the box around it. */
const drawn = (el: Locator) =>
  el
    .locator("svg")
    .first()
    .evaluate((svg) => {
      const { x, y, width, height } = svg.getBoundingClientRect();
      return [x + width / 2, y + height / 2].map((n) => Math.round(n * 10) / 10);
    });

async function openMenu(page: Page) {
  await opener(page).tap();
  await expect(menu(page)).toBeVisible();
}

test.describe("on a phone", () => {
  test.use(phone);

  test("the menu fills the screen, its cross and wordmark stand where the page's bar has them, and the page stays where it was", async ({ page }) => {
    await open(page, "/components/segmented");
    const panel = page.locator("#k-panel");
    await panel.evaluate((el) => el.scrollTo({ top: 300, behavior: "instant" }));
    const bar = page.getByRole("banner");
    const [cross, wordmark] = [await drawn(opener(page)), await drawn(bar.getByRole("link", { name: "Kaeso UI home" }))];
    await openMenu(page);
    expect(await menu(page).boundingBox()).toEqual({ x: 0, y: 0, width: 390, height: 844 });
    expect(await drawn(menu(page).getByRole("button", { name: "Close navigation" }))).toEqual(cross);
    expect(await drawn(menu(page).getByRole("link", { name: "Kaeso UI home" }))).toEqual(wordmark);
    await expect(field(page)).not.toBeFocused();
    await menu(page).getByRole("button", { name: "Close navigation" }).tap();
    await expect(menu(page)).toHaveCount(0);
    expect(await panel.evaluate((el) => el.scrollTop)).toBe(300);
    await expect(opener(page)).toBeFocused();
  });

  test("the family of the current page is open and the others are folded; a row leads to its page", async ({ page }) => {
    await open(page, "/components/segmented");
    await openMenu(page);
    await expect(family(page, "Choosing one or some")).toHaveAttribute("aria-expanded", "true");
    await expect(menu(page).locator('[aria-expanded="true"]')).toHaveCount(1);
    await expect(menu(page).getByRole("link", { name: "Segmented" })).toHaveAttribute("aria-current", "page");
    await family(page, "Layers").tap();
    await menu(page).getByRole("link", { name: "Dialog", exact: true }).tap();
    await expect(page).toHaveURL(/\/components\/dialog$/);
    await expect(menu(page)).toHaveCount(0);
    await openMenu(page);
    await expect(menu(page).getByRole("link", { name: "Dialog", exact: true })).toHaveAttribute("aria-current", "page");
    await expect(menu(page).locator('[aria-expanded="true"]')).toHaveCount(2);
  });

  test("the field finds names in place, and Enter opens the best", async ({ page }) => {
    await open(page, "/components/segmented");
    await openMenu(page);
    await field(page).tap();
    await page.keyboard.type("select");
    await expect(names(page).first()).toHaveText("Select");
    await expect(menu(page).locator("[aria-expanded]").and(menu(page).locator("[data-site-nav-list] *"))).toHaveCount(0);
    await page.keyboard.press("Escape");
    await expect(field(page)).toHaveValue("");
    await expect(family(page, "Choosing one or some")).toHaveAttribute("aria-expanded", "true");
    await page.keyboard.type("no such thing");
    await expect(menu(page).getByText("No page by that name").last()).toBeVisible();
    await expect(names(page)).toHaveCount(0);
    await menu(page).getByRole("button", { name: "Clear search" }).tap();
    await field(page).tap();
    await page.keyboard.type("dropdown");
    await expect(names(page).first()).toBeVisible();
    await field(page).fill("table");
    await expect(names(page).first()).toHaveText("Table");
    await page.keyboard.press("Enter");
    await expect(page).toHaveURL(/\/components\/table$/);
    await expect(menu(page)).toHaveCount(0);
  });

  test("another language keeps the menu open, its families and the list where they were, and closing it leads back to the button", async ({ page }) => {
    await open(page, "/components/segmented");
    await openMenu(page);
    for (const name of ["Fields", "Buttons and links", "Messages"]) await family(page, name).tap();
    const list = page.locator("[data-site-nav-list]");
    await list.evaluate((el) => el.scrollTo({ top: 330, behavior: "instant" }));
    await settle(page);
    await menu(page).getByRole("button", { name: /^Language/ }).tap();
    await page.getByRole("menuitemradio", { name: "Deutsch" }).tap();
    await expect(page).toHaveURL(/\/de\/components\/segmented$/);
    await settle(page);
    const german = page.locator("[data-nav-sheet][role=dialog]");
    for (const name of ["Felder", "Auswählen", "Meldungen"]) await expect(german.getByRole("button", { name })).toHaveAttribute("aria-expanded", "true");
    expect(await list.evaluate((el) => el.scrollTop)).toBe(330);
    await german.getByRole("button", { name: "Navigation schließen" }).tap();
    await expect(german).toHaveCount(0);
    await expect(page.getByRole("banner").getByRole("button", { name: "Navigation öffnen" })).toBeFocused();
  });

  test("the menu opens where it was left, with the current page in sight", async ({ page }) => {
    await open(page, "/components/segmented");
    await openMenu(page);
    for (const name of ["Fields", "Layers", "Small marks"]) await family(page, name).tap();
    const list = page.locator("[data-site-nav-list]");
    const row = menu(page).getByRole("link", { name: "Menu", exact: true });
    await row.evaluate((el) => el.scrollIntoView({ block: "center", behavior: "instant" }));
    await settle(page);
    const place = await list.evaluate((el) => el.scrollTop);
    expect(place).toBeGreaterThan(100);
    await row.tap();
    await expect(page).toHaveURL(/\/components\/menu$/);
    await openMenu(page);
    expect(await list.evaluate((el) => el.scrollTop)).toBe(place);
    await menu(page).getByRole("button", { name: "Close navigation" }).tap();
    // Come to from elsewhere, a page shows its own family alone, and its row.
    await page.goBack();
    await expect(page).toHaveURL(/\/components\/segmented$/);
    await settle(page);
    await openMenu(page);
    await expect(menu(page).locator('[data-site-nav-list] [aria-expanded="true"]')).toHaveCount(1);
    await expect(menu(page).getByRole("link", { name: "Segmented" })).toBeInViewport();
  });

  test("until its code has come the menu shows a line with the way out, and a window that becomes wide closes it", async ({ page }) => {
    let go!: () => void;
    const held = new Promise<void>((resolve) => (go = resolve));
    await page.route(/\/PhoneMenu\.[\w-]+\.js$/, async (route) => {
      await held;
      await route.continue();
    });
    await page.goto("/components/segmented", { waitUntil: "commit" });
    const button = opener(page);
    await expect.poll(() => button.evaluate((el) => Boolean((el as HTMLButtonElement).onclick))).toBe(true);
    const cross = await drawn(button);
    await button.tap();
    const close = menu(page).getByRole("button", { name: "Close navigation" });
    expect(await drawn(close)).toEqual(cross);
    await expect(field(page)).toHaveCount(0);
    await close.tap();
    await expect(menu(page)).toHaveCount(0);
    await button.tap();
    go();
    await expect(field(page)).toBeVisible();
    await page.setViewportSize({ width: 844, height: 900 });
    await expect(menu(page)).toHaveCount(0);
    await expect(page.locator("[data-docs-list]:visible")).toHaveCount(1);
  });

  test.describe("with motion", () => {
    test.use({ reducedMotion: "no-preference" });

    test("the menu is there and gone from one frame to the next, and nothing moves with it", async ({ page }) => {
      await open(page, "/components/segmented");
      // Every frame until it is done, however slow the machine: only what is shown counts, not how long it took.
      const press = (name: string, shown: boolean) =>
        page.evaluate(
          ([label, wanted]) =>
            new Promise<{ places: string[]; moving: number }>((resolve) => {
              const sheet = () => document.querySelector<HTMLElement>("[data-nav-sheet]");
              const places = new Set<string>();
              let moving = 0;
              let left = 10;
              const look = () => {
                const at = sheet()?.getBoundingClientRect();
                places.add(!at || at.right <= 0 ? "away" : at.left === 0 ? "there" : `at ${at.left}`);
                const around = [...document.querySelectorAll("[data-nav-sheet], [data-backdrop], #k-panel, header, main")];
                moving += around.flatMap((el) => el.getAnimations()).filter((a) => a.playState === "running").length;
                if ((sheet()?.getAttribute("role") === "dialog") === wanted) left -= 1;
                if (left) requestAnimationFrame(look);
                else resolve({ places: [...places], moving });
              };
              const button = [...document.querySelectorAll<HTMLElement>(`button[aria-label="${label}"]`)].find((el) => el.checkVisibility() && !el.closest("[inert]"))!;
              button.click();
              look();
            }),
          [name, shown] as const,
        );
      const opened = await press("Open navigation", true);
      expect(opened.moving).toBe(0);
      expect(opened.places.filter((place) => place !== "away")).toEqual(["there"]);
      const closed = await press("Close navigation", false);
      expect(closed.moving).toBe(0);
      expect(closed.places.filter((place) => place !== "there")).toEqual(["away"]);
    });
  });

  for (const colorScheme of ["light", "dark"] as const)
    test(`the menu passes axe in ${colorScheme}, folded and searched`, async ({ page }) => {
      await page.emulateMedia({ colorScheme });
      await open(page, "/components/segmented");
      await openMenu(page);
      const check = async () => {
        await settle(page);
        const { violations } = await new AxeBuilder({ page })
          .include("[data-nav-sheet]")
          .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
          .analyze();
        expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target).join(", ")}`)).toEqual([]);
      };
      await check();
      await field(page).fill("ta");
      await check();
    });
});

for (const [width, height] of [
  [320, 640],
  [390, 844],
  [430, 932],
  [844, 390],
] as const)
  test.describe(`at ${width} × ${height}`, () => {
    test.use({ ...phone, viewport: { width, height } });

    test("every name is whole, and the second column stands on one line", async ({ page }) => {
      await open(page, "/components/segmented");
      await openMenu(page);
      expect(await menu(page).boundingBox()).toEqual({ x: 0, y: 0, width, height });
      await menu(page)
        .locator('[data-site-nav-list] [aria-expanded="false"]')
        .evaluateAll((all) => all.forEach((el) => (el as HTMLElement).click()));
      await expect(menu(page).locator('[data-site-nav-list] [aria-expanded="false"]')).toHaveCount(0);
      await settle(page);
      const lists = await menu(page)
        .locator("[data-site-nav-list] ul")
        .evaluateAll((all) =>
          all.map((ul) => {
            const rows = [...ul.querySelectorAll("[data-name]")];
            return {
              cut: rows.filter((name) => name.scrollWidth > name.clientWidth).map((name) => name.textContent),
              out: rows.filter((name) => name.getBoundingClientRect().right > innerWidth - 8).map((name) => name.textContent),
              lines: [...new Set(rows.map((name) => Math.round(name.getBoundingClientRect().left)))],
              // 40px rows without gaps.
              heights: [...new Set([...ul.children].map((li) => Math.round(li.getBoundingClientRect().height)))],
            };
          }),
        );
      expect(lists.length).toBeGreaterThan(5);
      expect(lists.flatMap((l) => [...l.cut, ...l.out])).toEqual([]);
      expect([...new Set(lists.flatMap((l) => l.heights))]).toEqual([40]);
      const all = [...new Set(lists.flatMap((l) => l.lines))];
      expect(all).toHaveLength(width >= 640 ? 4 : 2);
      // A family in one column is the exception, for a name too long for half the width.
      expect(lists.filter((l) => l.lines.length > 1).length).toBeGreaterThan(lists.length / 2);
    });
  });

for (const [what, use, row, beside] of [
  ["a small window on a computer", { viewport: { width: 390, height: 844 } }, 30, false],
  ["a window of 768px", { viewport: { width: 768, height: 900 } }, 30, true],
  ["a tablet held upright", { viewport: { width: 820, height: 1180 }, hasTouch: true, isMobile: true }, 36, true],
] as const)
  test.describe(what, () => {
    test.use(use);

    test("shows the sidebar as a computer does", async ({ page }) => {
      await open(page, "/components/segmented");
      if (beside) await expect(opener(page)).toBeHidden();
      else await opener(page).click();
      const list = (beside ? page : menu(page)).locator("[data-docs-list]:visible");
      await expect(list).toBeVisible();
      await expect(page.locator("[data-site-nav]")).toHaveCount(0);
      const box = (await list.getByRole("link", { name: "Segmented" }).boundingBox())!;
      expect(box.height).toBe(row);
      // Over the page it is a sheet of its own width, 320 for a finger and for long names.
      expect(box.width).toBeLessThan(beside ? 260 : 320);
      if (beside) expect((await page.getByRole("main").boundingBox())!.x).toBeGreaterThanOrEqual(232);
    });
  });

test("a frame that is only a part of the page shows its sidebar from 1024px of the window", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 900 });
  await open(page, "/components/sidebar");
  const frame = page.locator('[data-app-frame="parent"]').first();
  await expect(frame.locator("[data-sidebar-root]")).toHaveCount(0);
  await expect(frame.getByRole("button", { name: "Open navigation" }).first()).toBeVisible();
  await page.setViewportSize({ width: 1100, height: 900 });
  await expect(frame.locator("[data-sidebar-root]").first()).toBeVisible();
});
