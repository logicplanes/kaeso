import { expect } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";

const org = "/orgs/org_northwind";
const FINGER = 44;
const HOURS = { requests: [5], errors: [0], tokens: [5000], cost: ["0.05"] };
const used = (requests: number) => ({ requests, errors: 0, tokens: requests * 1000, cost: "1" });

// More projects and models than a phone has rows for, so the rest always stands in one line.
const many = {
  projects: Array.from({ length: 9 }, (_, i) => ({ project_id: `proj_${i}`, so_far: used(90 - i), usual_by_now: null, hours: HOURS })),
  projects_total: 9,
  models: Array.from({ length: 9 }, (_, i) => ({ key: `openai/model-${i}`, name: `Model ${i}`, so_far: used(90 - i), hours: HOURS })),
  models_total: 9,
};

for (const [locale, more] of [
  ["en", "4 more"],
  ["de", "4 weitere"],
  ["zh-CN", "另外 4 个"],
] as const)
  for (const [whose, path] of [
    ["an organization's", org],
    ["a project's", `${org}/projects/proj_checkout`],
  ] as const)
    test(`on ${whose} Overview in ${locale} the line for the rest is as high as a finger on a phone, and stays as it is on a computer`, async ({
      browser,
      answers,
    }) => {
      const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, reducedMotion: "reduce" });
      const tab = await context.newPage();
      await served(tab, answers);
      const change = (address: RegExp, to: (body: Record<string, unknown>) => object) =>
        context.route(address, async (route) => {
          const answer = await answers.answer(route.request().url(), "GET", null);
          const body = JSON.parse(answer.body) as Record<string, unknown>;
          await route.fulfill({ ...answer, body: JSON.stringify({ ...body, ...to(body) }) }).catch(() => {});
        });
      await change(/\/auth\/session(\?|$)/, () => ({ locale }));
      await change(/\/overview(\?|$)/, ({ today }) => ({ today: { ...(today as object), ...many } }));
      await tab.goto(ORIGIN + path);
      const rest = tab.locator("main").getByRole("link").filter({ hasText: more });
      await expect(rest).toBeVisible({ timeout: 20_000 });
      // "Set a budget" is a word in a line, whose area for a finger reaches over it.
      const heights = await tab
        .locator("main .today-low a:not(.tap-target)")
        .evaluateAll((links) => links.map((link) => (link as unknown as { offsetHeight: number }).offsetHeight).filter((height) => height > 0));
      expect(heights.length, "the month, five rows and the rest").toBeGreaterThanOrEqual(7);
      expect(Math.min(...heights)).toBeGreaterThanOrEqual(FINGER);
      expect((await rest.boundingBox())?.height).toBe(FINGER);
      await tab.setViewportSize({ width: 1440, height: 900 });
      const onComputer = tab.locator("main .today-low a").last();
      await expect.poll(async () => (await onComputer.boundingBox())?.height).toBe(36);
      await context.close();
    });
