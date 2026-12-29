import { expect } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";

const org = "/orgs/org_northwind";
const project = `${org}/projects/proj_checkout`;

// Both pages measure their own rooms, and what they measure must not change what they measure: WebKit throws a loop of that.
for (const [name, path] of [
  ["an organization's Analytics", `${org}/analytics`],
  ["a project's Analytics", `${project}/analytics`],
  ["an open tile", `${org}/analytics?open=proj_checkout`],
  ["the list", `${org}/analytics?view=list`],
  ["an organization's Overview", org],
  ["a project's Overview", project],
] as const)
  test(`${name} throws nothing, in no window and while it changes`, async ({ browser, answers }) => {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const tab = await context.newPage();
    const problems: string[] = [];
    tab.on("pageerror", (error) => problems.push(error.message));
    await tab.exposeFunction("problem", (message: string) => problems.push(message));
    await tab.addInitScript({ content: `addEventListener("error", (e) => window.problem(e.message))` });
    await served(tab, answers);
    for (const width of [1440, 560, 390]) {
      await tab.setViewportSize({ width, height: 900 });
      await tab.goto(ORIGIN + path);
      await expect(tab.getByRole("heading", { level: 1 })).toBeVisible({ timeout: 20_000 });
      await tab.waitForLoadState("networkidle");
      for (const next of [width + 60, width - 30, width]) {
        await tab.setViewportSize({ width: next, height: 900 });
        await tab.waitForTimeout(150);
      }
    }
    expect([...new Set(problems)]).toEqual([]);
    await context.close();
  });
