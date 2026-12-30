import { expect, type Page } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";

const org = "/orgs/org_northwind";
const at = (tab: Page) => new URL(tab.url());
const said = (tab: Page, name: string) => at(tab).searchParams.get(name);

for (const [device, options] of [
  ["a computer", { viewport: { width: 1440, height: 900 } }],
  ["a phone", { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }],
] as const)
  test(`Back undoes a step on Analytics' board before it leaves the page, on ${device}`, async ({ browser, answers }) => {
    const context = await browser.newContext({ ...options, reducedMotion: "reduce" });
    const tab = await context.newPage();
    await served(tab, answers);
    await tab.goto(ORIGIN + org);
    await expect(tab.getByRole("slider")).toBeVisible({ timeout: 20_000 });
    if (device === "a phone") await tab.getByRole("button", { name: "Open navigation" }).click();
    await tab.getByRole("link", { name: "Analytics", exact: true }).click();
    const board = tab.getByRole("group", { name: "Cost by Projects" });
    const tile = board.getByRole("region").first().getByRole("button").first();
    const all = tab.getByRole("button", { name: "All projects" });
    await expect(tile).toBeVisible({ timeout: 20_000 });
    const entries = () => tab.evaluate<number>("history.state.__TSR_index");
    const start = await entries();

    await tile.click();
    await expect(all).toBeVisible();
    if (device === "a phone") expect((await all.boundingBox())?.x).toBe(16);
    await tab.goBack();
    await expect(all).toHaveCount(0);
    expect(at(tab).pathname).toBe(`${org}/analytics`);
    expect(said(tab, "open")).toBeNull();

    // The page's own button goes the same way, so no second one stands behind the board.
    await tile.click();
    await all.click();
    await expect(all).toHaveCount(0);
    expect(await entries()).toBe(start);

    await tab.getByRole("button", { name: "View as list" }).click();
    await expect.poll(() => said(tab, "view")).toBe("list");
    await tab.goBack();
    await expect(tile).toBeVisible();
    expect(said(tab, "view")).toBeNull();
    await tab.goBack();
    await expect(tab.getByRole("slider")).toBeVisible();
    expect(at(tab).pathname).toBe(org);
    await context.close();
  });
