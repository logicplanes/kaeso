import { expect, type Page } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";

const org = "/orgs/org_northwind";
const project = `${org}/projects/proj_checkout`;

type Box = Record<"x" | "y" | "w" | "h", number>;

/** The tiles of the board, or of its shape while the figures are on their way, by the names of their places. */
const tilesOf = (tab: Page) =>
  tab.evaluate<Record<string, Box>>(`(() => {
    const out = {};
    for (const el of document.querySelectorAll("main .today-board > *, main .today-low > *")) {
      const { x, y, width: w, height: h } = el.getBoundingClientRect();
      if (w && !el.classList.contains("today-low")) out[getComputedStyle(el).gridRowStart] = { x, y, w, h };
    }
    return out;
  })()`);

const place = (tiles: Record<string, Box>, of: string): Box => {
  const box = tiles[of];
  if (!box) throw new Error(`The board has no ${of}.`);
  return box;
};

for (const [name, path] of [
  ["an organization's", org],
  ["a project's", project],
] as const)
  test(`${name} Overview is one bento at every width down to a phone's, and has its shape while it waits`, async ({ browser, answers }) => {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" });
    const tab = await context.newPage();
    await served(tab, answers);
    // Without a release's banner over it, whose room only a second visit knows (outline.spec.ts).
    await context.route(/\/me\/whats-new(\?|$)/, async (route) => {
      const news = await answers.answer(route.request().url(), "GET", null);
      await route.fulfill({ ...news, body: JSON.stringify({ ...(JSON.parse(news.body) as object), updated: false, releases: [] }) });
    });
    let go = () => {};
    let held = new Promise<void>((resolve) => (go = resolve));
    await context.route(/\/overview(\?|$)/, async (route) => {
      await held;
      await route.fallback();
    });
    for (const width of [1440, 1160, 1080, 920, 840, 760, 680]) {
      held = new Promise<void>((resolve) => (go = resolve));
      await tab.setViewportSize({ width, height: 900 });
      await tab.goto(ORIGIN + path);
      await expect(tab.locator("main .today-board[aria-busy]")).toBeVisible({ timeout: 20_000 });
      const waiting = await tilesOf(tab);
      go();
      await expect(tab.getByRole("slider")).toBeVisible({ timeout: 20_000 });
      const tiles = await tilesOf(tab);
      const [dial, need, one, two, month, hours] = ["dial", "need", "one", "two", "month", "hours"].map((of) => place(tiles, of)) as [
        Box,
        Box,
        Box,
        Box,
        Box,
        Box,
      ];
      const at = `in a window of ${width}`;
      expect(need.x, `what needs somebody is beside the dial ${at}`).toBeGreaterThan(dial.x + dial.w);
      expect(need.y, at).toBeCloseTo(dial.y, 0);
      expect(one.y, `the small dials stand under it ${at}`).toBeGreaterThan(need.y + need.h);
      expect(two.y, at).toBeCloseTo(one.y, 0);
      expect(month.x, `the month begins where the dial does ${at}`).toBeCloseTo(dial.x, 0);
      expect(hours.x + hours.w, `the last row ends where the first does ${at}`).toBeCloseTo(need.x + need.w, 0);
      expect(
        await tab.evaluate(`(() => { const b = document.querySelector("main [data-frame-body]"); return b.scrollWidth - b.clientWidth; })()`),
        `nothing scrolls sideways ${at}`,
      ).toBeLessThanOrEqual(0);
      for (const [of, box] of Object.entries(tiles))
        for (const side of ["x", "y", "w", "h"] as const)
          expect(
            Math.abs(box[side] - place(waiting, of)[side]),
            `${of}'s ${side} while it waits ${at}: ${place(waiting, of)[side]}, then ${box[side]}`,
          ).toBeLessThan(40);
    }
    await tab.setViewportSize({ width: 600, height: 900 });
    // Two have no room beside each other any more.
    await expect
      .poll(async () => {
        const tiles = await tilesOf(tab);
        return place(tiles, "need").y - place(tiles, "dial").y - place(tiles, "dial").h;
      })
      .toBeGreaterThan(0);
    await context.close();
  });
