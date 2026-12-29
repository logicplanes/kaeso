import { expect } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";
import { goTo, noteNames, seenNames } from "./browser.js";

const ORG = "/orgs/org_northwind";
const PROVIDERS = { path: `${ORG}/providers`, name: "Providers" };
const ROUTE = { path: `${ORG}/projects/proj_checkout/models/aliases/al_fast`, name: "Models" };
// How long a page may take before its shape shows is 450 ms (src/router.tsx); the rest is for the frame that draws it.
const USUAL = 700;

// The router goes on to the route that waits below one that is ready (patches/). A project's own answers come before its page's, so
// on the way into one that happens while the shape stands there.
for (const [way, first, second] of [
  ["deeper", PROVIDERS, ROUTE],
  ["less deep", ROUTE, PROVIDERS],
] as const)
  test(`a second slow page, ${way} than the first, takes the place of the first one's shape in time, and the place is never empty`, async ({
    browser,
    answers,
  }) => {
    const context = await browser.newContext();
    const tab = await context.newPage();
    await served(tab, answers);
    let slow = false;
    await context.route("**/platform/**", async (route) => {
      if (slow) await new Promise((resolve) => setTimeout(resolve, 1_500));
      await route.fallback();
    });
    await tab.goto(`${ORIGIN}${ORG}/projects`);
    const name = tab.getByRole("heading", { level: 1 });
    await expect(name).toHaveText("Projects");
    await tab.waitForLoadState("networkidle");
    slow = true;
    await tab.evaluate(noteNames);
    await tab.evaluate(goTo, first.path);
    await expect(name).toHaveText(first.name);
    await tab.evaluate(goTo, second.path);
    await expect(name).toHaveText(second.name);
    // Both of its rounds of answers, and the second in between for the router to go on.
    await tab.waitForTimeout(4_000);
    const seen = await tab.evaluate(seenNames);
    expect(seen.map((each) => each.name)).not.toContain("");
    const came = seen.findIndex((each) => each.name === second.name && each.after === second.path);
    expect(seen[came]?.ms, JSON.stringify(seen)).toBeLessThan(USUAL);
    expect(seen.slice(came).map((each) => each.name)).not.toContain(first.name);
    await context.close();
  });
