import { expect } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";
import { frames } from "./build";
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

// On a slow line, or a computer that is busy, the press can come before the shape's own code.
test("a slow page's shape that isn't there yet leaves the last page where it is, and then comes", async ({ browser, answers }) => {
  expect(frames.map((frame) => frame.name).sort()).toEqual(["page-pending", "route-pending"]);
  for (const late of frames) {
    const context = await browser.newContext();
    const tab = await context.newPage();
    await served(tab, answers);
    let arrive = () => {};
    const arrived = new Promise<void>((resolve) => (arrive = resolve));
    await tab.route(`**${late.file}`, async (route) => {
      await arrived;
      await route.fallback();
    });
    let slow = false;
    let answer = () => {};
    const answered = new Promise<void>((resolve) => (answer = resolve));
    await context.route("**/platform/**", async (route) => {
      if (slow) await answered;
      await route.fallback();
    });
    await tab.goto(`${ORIGIN}${ORG}/projects`);
    const name = tab.getByRole("heading", { level: 1 });
    await expect(name).toHaveText("Projects");
    slow = true;
    await tab.evaluate(noteNames);
    await tab.evaluate(goTo, ROUTE.path);
    // Well after the router would show the shape (src/router.tsx).
    await tab.waitForTimeout(1_500);
    expect(
      (await tab.evaluate(seenNames)).map((each) => each.name),
      `without ${late.name}`,
    ).toEqual(["Projects"]);
    arrive();
    await expect(name).toHaveText(ROUTE.name);
    await expect(tab.locator("main [data-bars-at-once]").first(), "it is the shape").toBeVisible();
    answer();
    expect(
      (await tab.evaluate(seenNames)).map((each) => each.name),
      `once ${late.name} came`,
    ).toEqual(["Projects", ROUTE.name]);
    await context.close();
  }
});

test("a slow page whose shape can't be fetched takes the last page's place once it is there itself", async ({ browser, answers }) => {
  const context = await browser.newContext();
  const tab = await context.newPage();
  await served(tab, answers);
  await tab.route(`**${frames.find((frame) => frame.name === "page-pending")?.file}`, (route) => route.abort("connectionfailed"));
  let slow = false;
  await context.route("**/platform/**", async (route) => {
    if (slow) await new Promise((resolve) => setTimeout(resolve, 1_000));
    await route.fallback();
  });
  await tab.goto(`${ORIGIN}${ORG}/projects`);
  const name = tab.getByRole("heading", { level: 1 });
  await expect(name).toHaveText("Projects");
  slow = true;
  await tab.evaluate(noteNames);
  await tab.evaluate(goTo, ROUTE.path);
  // The page itself, not its shape, which goes by the name of its place.
  await expect(name).toHaveText("fast");
  expect((await tab.evaluate(seenNames)).map((each) => each.name)).toEqual(["Projects", "fast"]);
  await context.close();
});
