import { expect, type Browser, type Page } from "@playwright/test";
import { ORIGIN, served, test, type Answers } from "./answers";

const NAMES = ["Checkout", "Search", "Support", "Research", "Internal"];
// Each project's requests and tokens: by tokens the fourth stands second, and two others make room for it.
const REQUESTS = [500, 400, 300, 200, 100];
const TOKENS = [50_000, 30_000, 20_000, 40_000, 10_000];
const TOKENS_ORDER = ["Checkout", "Research", "Search", "Support", "Internal"];

type Json = Record<string, unknown>;
type Places = Record<string, number>;

/** The overview of an organization whose projects rank one way by requests and another by tokens, its glides slow enough to be held on the way. */
async function open(browser: Browser, answers: Answers, reducedMotion: "reduce" | "no-preference" = "no-preference"): Promise<Page> {
  const context = await browser.newContext({ viewport: { width: 1440, height: 1100 }, reducedMotion });
  const tab = await context.newPage();
  await served(tab, answers);
  const body = async (url: string) => JSON.parse((await answers.answer(url, "GET", null)).body) as { data: Json[] };
  await context.route(/\/platform\/v1\/orgs\/[^/]+\/(projects|usage)(\?|$)/, async (route) => {
    const url = route.request().url();
    const found = await body(url);
    const one = found.data[0] ?? {};
    const byProject = url.includes("by=project");
    if (url.includes("/usage") && !byProject) return route.fulfill({ json: found });
    const data = NAMES.map((name, i) =>
      byProject ? { ...one, key: `proj_${name}`, requests: REQUESTS[i], input_tokens: TOKENS[i], output_tokens: 0 } : { ...one, id: `proj_${name}`, name },
    );
    return route.fulfill({ json: { ...found, data } });
  });
  await tab.goto(`${ORIGIN}/orgs/org_northwind?range=30d`);
  await expect.poll(() => order(tab)).toEqual(NAMES);
  await tab.addStyleTag({ content: ":root { --k-duration-chart: 2400ms !important; }" });
  // The rows of a page that has just come still find their height.
  await tab.waitForTimeout(500);
  return tab;
}

interface Motion {
  currentTime: number;
  effect: { getComputedTiming(): { duration: number } };
  pause(): void;
  finish(): void;
}
interface Row {
  dataset: { id: string };
  getBoundingClientRect(): { top: number };
  getAnimations(): Motion[];
}
interface List {
  children: Iterable<Row>;
  getBoundingClientRect(): { top: number };
}
interface Tab {
  textContent: string;
  click(): void;
}
interface InPage {
  document: { querySelectorAll(selector: string): Iterable<unknown> };
  requestAnimationFrame(then: () => void): number;
}

const PROJECTS = 'ol[aria-label="Projects"]';
const list = (tab: Page) => tab.locator(PROJECTS).last();
const order = (tab: Page) =>
  list(tab)
    .locator(":scope > li[data-id]")
    .evaluateAll((rows) => rows.map((row) => (row as unknown as Row).dataset.id.slice(5)));

/** Where each row is seen, from the top of the list. */
const places = (tab: Page) =>
  list(tab).evaluate((el): Places => {
    const ol = el as unknown as List;
    const { top } = ol.getBoundingClientRect();
    return Object.fromEntries([...ol.children].map((row) => [row.dataset.id.slice(5), row.getBoundingClientRect().top - top]));
  });

/** Presses a figure and stops every row's motion where it begins, in one go: a search for the figure first would press later. */
const pressed = (tab: Page, name: string) =>
  tab.evaluate(
    ({ name, projects }) =>
      new Promise<void>((done) => {
        const { document, requestAnimationFrame } = globalThis as unknown as InPage;
        const rows = () => [...(([...document.querySelectorAll(projects)] as List[]).at(-1)?.children ?? [])];
        const order = () =>
          rows()
            .map((row) => row.dataset.id)
            .join();
        const was = order();
        const figure = ([...document.querySelectorAll('[role="tab"]')] as Tab[]).find((tab) => tab.textContent.startsWith(name));
        if (!figure) throw new Error(`The page has no figure ${name}.`);
        figure.click();
        const next = () => {
          if (order() === was) return void requestAnimationFrame(next);
          for (const motion of rows().flatMap((row) => row.getAnimations())) {
            motion.pause();
            motion.currentTime = 0;
          }
          done();
        };
        next();
      }),
    { name, projects: PROJECTS },
  );

/** Puts every row's motion at the same share of its time; 1 lets it end. */
const reach = (tab: Page, share: number) =>
  list(tab).evaluate(async (el, share) => {
    const { requestAnimationFrame } = globalThis as unknown as InPage;
    for (const motion of [...(el as unknown as List).children].flatMap((row) => row.getAnimations())) {
      if (share === 1) motion.finish();
      else motion.currentTime = share * motion.effect.getComputedTiming().duration;
    }
    for (let i = 0; i < 3; i++) await new Promise<void>((drawn) => requestAnimationFrame(drawn));
  }, share);

function near(seen: Places, expected: Places, when: string) {
  for (const id of NAMES)
    expect(Math.abs((seen[id] ?? Number.NaN) - (expected[id] ?? Number.NaN)), `${id} ${when}: ${seen[id]}, not ${expected[id]}`).toBeLessThan(1.5);
}

/** Where the rows are when each has `share` of its way behind it. */
const between = (from: Places, to: Places, share: number): Places =>
  Object.fromEntries(NAMES.map((id) => [id, (from[id] ?? 0) + share * ((to[id] ?? 0) - (from[id] ?? 0))]));

test("the rows of a ranking glide together from where they stood to their new places, there and back", async ({ browser, answers }) => {
  const tab = await open(browser, answers);
  for (const [name, expected] of [
    ["Tokens", TOKENS_ORDER],
    ["Requests", NAMES],
  ] as const) {
    const before = await places(tab);
    await pressed(tab, name);
    expect(await order(tab)).toEqual(expected);
    near(await places(tab), before, "at the start");
    await reach(tab, 0.5);
    const halfway = await places(tab);
    await reach(tab, 1);
    const after = await places(tab);
    expect(NAMES.toSorted((a, b) => (after[a] ?? 0) - (after[b] ?? 0))).toEqual(expected);
    const moved = NAMES.find((id) => Math.abs((after[id] ?? 0) - (before[id] ?? 0)) > 1) ?? "";
    const share = ((halfway[moved] ?? 0) - (before[moved] ?? 0)) / ((after[moved] ?? 0) - (before[moved] ?? 0));
    expect(share).toBeGreaterThan(0.2);
    expect(share).toBeLessThan(0.99);
    near(halfway, between(before, after, share), "on the way");
  }
  await tab.context().close();
});

test("a second press in the middle of the glide takes each row on from where it is seen", async ({ browser, answers }) => {
  const tab = await open(browser, answers);
  const stood = await places(tab);
  await pressed(tab, "Tokens");
  await reach(tab, 0.4);
  const seen = await places(tab);
  expect(Math.abs((seen["Research"] ?? 0) - (stood["Research"] ?? 0))).toBeGreaterThan(5);
  await pressed(tab, "Requests");
  near(await places(tab), seen, "at the second press");
  await reach(tab, 1);
  near(await places(tab), stood, "at the end");
  await tab.context().close();
});

test("with reduced motion the rows stand at their new places at once", async ({ browser, answers }) => {
  const tab = await open(browser, answers, "reduce");
  await pressed(tab, "Tokens");
  const seen = await places(tab);
  expect(NAMES.toSorted((a, b) => (seen[a] ?? 0) - (seen[b] ?? 0))).toEqual(TOKENS_ORDER);
  await reach(tab, 1);
  near(await places(tab), seen, "afterwards");
  await tab.context().close();
});
