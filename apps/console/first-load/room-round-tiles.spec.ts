import { readFileSync } from "node:fs";
import { expect, type Page } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";

const org = "/orgs/org_northwind";
const project = `${org}/projects/proj_checkout`;

/** What the app for Mac puts into a page: its marks, its window's measures and its own stylesheet. The page's header then stands over the card. */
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

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The room between a page's body and what stands in it, scrolled to its top: over the first thing, under the last, and beside them. */
const roomRound = (tab: Page) =>
  tab.evaluate<Record<"top" | "left" | "right" | "bottom", number>>(`(() => {
    const body = document.querySelector("main [data-frame-body]");
    const [out, page] = [body.getBoundingClientRect(), body.querySelector(".min-h-full")];
    const [first, last] = [page.firstElementChild.getBoundingClientRect(), page.lastElementChild.getBoundingClientRect()];
    const round = Math.round;
    return { top: round(first.top - out.top), left: round(last.left - out.left), right: round(out.left + body.clientWidth - last.right), bottom: round(body.scrollHeight - (last.bottom - out.top)) };
  })()`);

test.describe("a page of tiles", () => {
  for (const [name, path, shows, under] of [
    ["an organization's Overview, with a release over its board", org, ".today-dial [role=slider]", 8],
    ["a project's Overview", project, ".today-dial [role=slider]", 8],
    ["Analytics", `${org}/analytics`, "main .text-figure", 4],
  ] as const)
    test(`has the same room on all sides in the app for Mac, and in a browser less under its header: ${name}`, async ({ browser, answers }) => {
      for (const [script, top] of [
        [MAC, 24],
        [undefined, under],
      ] as const) {
        const context = await browser.newContext({ viewport: { width: 1277, height: 832 }, reducedMotion: "reduce" });
        const tab = await context.newPage();
        if (script) await tab.addInitScript({ content: script });
        await served(tab, answers);
        await tab.goto(ORIGIN + path);
        await expect(tab.locator(shows)).toBeVisible({ timeout: 20_000 });
        await expect.poll(() => roomRound(tab)).toEqual({ top, left: 24, right: 24, bottom: 24 });
        await context.close();
      }
    });
});

test("both small dials are one size with their middles on one line, and the large one stands in the middle of its tile crosswise", async ({
  browser,
  answers,
}) => {
  for (const [width, height] of [
    [1277, 832],
    [1190, 768],
    [1600, 1000],
  ] as const) {
    const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce" });
    const tab = await context.newPage();
    await served(tab, answers);
    await tab.goto(ORIGIN + org);
    await expect(tab.getByRole("slider")).toBeVisible({ timeout: 20_000 });
    const boxOf = async (what: string, i = 0) => (await tab.locator(what).nth(i).boundingBox()) as Box;
    const middle = (b: Box) => [b.x + b.width / 2, b.y + b.height / 2] as const;
    const [one, two] = [await boxOf(".today-small svg"), await boxOf(".today-small svg", 1)];
    const [tileOne, tileTwo] = [await boxOf(".today-small"), await boxOf(".today-small", 1)];
    const at = `${width} x ${height}`;
    expect(one.width, at).toBe(two.width);
    // Beside each other, or on a narrower board one over the other: each in the same place of its tile.
    expect(Math.abs(middle(one)[1] - tileOne.y - (middle(two)[1] - tileTwo.y)), at).toBeLessThan(1);
    expect(Math.abs(tileOne.x + tileOne.width - middle(one)[0] - (tileTwo.x + tileTwo.width - middle(two)[0])), at).toBeLessThan(1);
    const [dial, tile] = [middle(await boxOf(".today-dial svg[role=slider]")), middle(await boxOf(".today-dial"))];
    expect(Math.abs(dial[0] - tile[0]), at).toBeLessThan(1.5);
    expect(Math.abs(dial[1] - tile[1]), at).toBeLessThan((await boxOf(".today-dial")).height / 10 + 1);
    await context.close();
  }
});

test("the small dials are drawn at once in the size they keep", async ({ browser, answers }) => {
  const context = await browser.newContext({ viewport: { width: 1600, height: 1000 }, reducedMotion: "reduce" });
  const tab = await context.newPage();
  // Every size they have had, seen after each change of the page.
  await tab.addInitScript({
    content: `window.sizes = new Set();
      new MutationObserver(() => {
        for (const dial of document.querySelectorAll(".today-small svg")) window.sizes.add(dial.getAttribute("width"));
      }).observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ["width"] });`,
  });
  await served(tab, answers);
  await tab.goto(ORIGIN + org);
  await expect(tab.locator(".today-small svg")).toHaveCount(2, { timeout: 20_000 });
  await tab.evaluate("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(done))))");
  const now = await tab.locator(".today-small svg").first().getAttribute("width");
  expect(await tab.evaluate("[...window.sizes]")).toEqual([now]);
  await context.close();
});
