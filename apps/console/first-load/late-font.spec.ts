import { expect } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";

const WIDTH = `(() => {
  const all = document.createTreeWalker(document, NodeFilter.SHOW_TEXT);
  while (all.nextNode()) {
    const at = all.currentNode.data.indexOf("KAESO_USAGE_REPORT");
    if (at < 0) continue;
    const name = document.createRange();
    name.setStart(all.currentNode, at);
    name.setEnd(all.currentNode, at + "KAESO_USAGE_REPORT".length);
    const { width } = name.getBoundingClientRect();
    if (width > 0) return width;
  }
  return 0;
})()`;

test("a name in capitals is as wide before the font arrives as after it, so its sentence keeps its lines", async ({ browser, answers }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  const tab = await context.newPage();
  await served(tab, answers);
  let arrive = () => {};
  const held = new Promise<void>((resolve) => (arrive = resolve));
  await context.route(/\/inter-latin-[^/]*\.woff2$/, async (route) => {
    await held;
    await route.fallback();
  });
  await context.route(/\/instance\/usage-report$/, async (route) => {
    const answer = await answers.answer(route.request().url(), "GET", null);
    await route.fulfill({ ...answer, body: JSON.stringify({ ...(JSON.parse(answer.body) as object), config: false, stopped_by: "config" }) });
  });
  await tab.goto(`${ORIGIN}/settings/instance/updates`, { waitUntil: "commit" });
  await expect.poll(() => tab.evaluate(WIDTH)).toBeGreaterThan(0);
  const before = (await tab.evaluate(WIDTH)) as number;
  arrive();
  await tab.waitForFunction(`[...document.fonts].some((f) => f.family.includes("Inter Variable") && f.status === "loaded")`);
  const after = (await tab.evaluate(WIDTH)) as number;
  expect(Math.abs(before / after - 1), `${before}px wide, then ${after}px`).toBeLessThan(0.04);
  await context.close();
});

// At 390px, the commonest width, the link behind that sentence stood there or not by a pixel.
test("on a phone, the switches for the maintainers stay as high as they are when the font arrives", async ({ browser, answers }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  const tab = await context.newPage();
  await served(tab, answers);
  let arrive = () => {};
  const held = new Promise<void>((resolve) => (arrive = resolve));
  await context.route(/\/inter-latin-[^/]*\.woff2$/, async (route) => {
    await held;
    await route.fallback();
  });
  for (const what of ["usage-report", "feedback"])
    await context.route(new RegExp(`/instance/${what}$`), async (route) => {
      const answer = await answers.answer(route.request().url(), "GET", null);
      await route.fulfill({ ...answer, body: JSON.stringify({ ...(JSON.parse(answer.body) as object), stopped_by: "config" }) });
    });
  await tab.goto(`${ORIGIN}/settings/instance/updates`, { waitUntil: "commit" });
  const heights = () =>
    Promise.all(
      ["See what it says", "See how it's sent"].map(async (name) => (await tab.getByRole("button", { name }).locator("xpath=../..").boundingBox())?.height),
    );
  await expect(tab.getByRole("button", { name: "See how it's sent" })).toBeVisible();
  await expect(tab.getByRole("button", { name: "See what it says" })).toBeVisible();
  const before = await heights();
  arrive();
  await tab.waitForFunction(`[...document.fonts].some((f) => f.family.includes("Inter Variable") && f.status === "loaded")`);
  expect(await heights()).toEqual(before);
  await context.close();
});
