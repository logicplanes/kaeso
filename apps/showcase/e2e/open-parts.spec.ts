import { expect, test, type Locator, type Page } from "@playwright/test";
import { PNG } from "pngjs";
import { open, settle } from "./support";

const ROOM = 5;

/** The sides of an element, brought to the middle of its list, where nothing of this colour is drawn on or around its edge. */
async function cutSides(page: Page, element: Locator, color: string) {
  // Safari keeps nothing in sight while a group opens above or around it.
  await element.evaluate((el) => el.scrollIntoView({ block: "center", behavior: "instant" }));
  await settle(page);
  const box = await element.boundingBox();
  if (!box) throw new Error("the element isn't on the page");
  const clip = { x: Math.floor(box.x) - ROOM, y: Math.floor(box.y) - ROOM, width: Math.ceil(box.width) + 2 * ROOM, height: Math.ceil(box.height) + 2 * ROOM };
  const { data, width, height } = PNG.sync.read(await page.screenshot({ clip, scale: "css" }));
  const wanted = color.match(/\d+/g)!.slice(0, 3).map(Number);
  const drawn = (x: number, y: number) => wanted.every((part, i) => Math.abs(data[(y * width + x) * 4 + i]! - part) < 24);
  const [midX, midY] = [Math.floor(width / 2), Math.floor(height / 2)];
  const near = [...Array(ROOM + 2).keys()];
  const sides = {
    left: near.some((n) => drawn(n, midY)),
    right: near.some((n) => drawn(width - 1 - n, midY)),
    top: near.some((n) => drawn(midX, n)),
    bottom: near.some((n) => drawn(midX, height - 1 - n)),
  };
  return Object.entries(sides).flatMap(([side, whole]) => (whole ? [] : [side]));
}

const focusColor = (page: Page) =>
  page.evaluate(() => {
    const probe = document.createElement("span");
    probe.style.color = "var(--k-focus)";
    document.body.append(probe);
    const color = getComputedStyle(probe).color;
    probe.remove();
    return color;
  });

for (const scheme of ["light", "dark"] as const) {
  test.describe(scheme, () => {
    test.use({ colorScheme: scheme });

    test("a row in an opened group shows its whole ring, on the chosen page and under the keyboard", async ({ page }) => {
      await open(page, "/components/meter");
      const group = page.locator("[data-docs-list] > div").filter({ has: page.getByRole("button", { name: "Charts and numbers" }) });
      const heading = group.getByRole("button", { name: "Charts and numbers" });
      await heading.click();
      await expect(heading).toHaveAttribute("aria-expanded", "false");
      await heading.click();
      const chosen = group.getByRole("link", { name: "Meter", exact: true });
      await expect(chosen).toHaveAttribute("aria-current", "page");
      const red = "rgb(255, 0, 0)";
      await chosen.evaluate((el, color) => el.style.setProperty("box-shadow", `0 0 0 1px ${color}`), red);
      expect(await cutSides(page, chosen, red)).toEqual([]);

      const next = group.getByRole("link", { name: "Sparkline", exact: true });
      await page.keyboard.press("Tab");
      await next.focus();
      expect(await cutSides(page, next, await focusColor(page))).toEqual([]);
    });
  });
}
