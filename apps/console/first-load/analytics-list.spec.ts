import { expect, type Page } from "@playwright/test";
import { ORIGIN, served, test } from "./answers";

const org = "/orgs/org_northwind";
const DAY = 86_400_000;

/** Numbers that repeat from run to run. */
const series = (seed: number) => () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const hash = (words: string) => [...words].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 2147483646, 7) + 1;
const MEASURES = ["cost", "requests", "tokens", "errors"] as const;
type Measure = (typeof MEASURES)[number];

interface Row {
  key: string | null;
  requests: number;
  errors: number;
  tokens: number;
  cost: number;
}
// More than a board has tiles for.
const MANY = 24;

/** The groups of a split: more than a list has room for, among them the log's own key for what it doesn't know, and one without a name. */
function rowsOf(by: string, days: number, only: string): Row[] {
  const next = series(hash(`${by} ${only}`));
  const count = only ? 9 : MANY;
  return Array.from({ length: count }, (_, i) => {
    const key =
      i === 3
        ? "other"
        : i === 5 && by !== "project"
          ? ""
          : `${by === "model" ? "openai/" : ""}${by}-${i}${i === 7 ? "-with-a-name-that-is-much-longer-than-any-column-has-room-for" : ""}`;
    const requests = 2 + Math.floor(next() * 28) * days + i;
    return {
      key,
      requests,
      errors: next() < 0.3 ? 0 : Math.floor(next() * requests),
      tokens: Math.floor(next() * 990),
      cost: Math.floor(next() * 90_000) / 100,
    };
  });
}
const sumOf = (rows: Row[]): Row => ({
  key: null,
  requests: rows.reduce((a, r) => a + r.requests, 0),
  errors: rows.reduce((a, r) => a + r.errors, 0),
  tokens: rows.reduce((a, r) => a + r.tokens, 0),
  cost: Math.round(rows.reduce((a, r) => a + r.cost, 0) * 100) / 100,
});
/** The groups an answer lists, the largest first, and then all others together. */
function shownOf(by: string, measure: Measure, days: number, only: string, top = MANY): { groups: Row[]; other: Row | undefined; total: Row; count: number } {
  const all = rowsOf(by, days, only).sort((a, b) => b[measure] - a[measure] || String(a.key).localeCompare(String(b.key)));
  const rest = all.slice(top);
  return { groups: all.slice(0, top), other: rest.length ? sumOf(rest) : undefined, total: sumOf(all), count: all.length };
}

/** The gateway's answer for an address. */
function answer(url: URL): unknown {
  const q = url.searchParams;
  const [by, measure, from, to] = [q.get("by") ?? "", q.get("top_by") as Measure, q.get("from") ?? "", q.get("to") ?? ""];
  const days = Math.round((Date.parse(to) - Date.parse(from)) / DAY) + 1;
  const only = ["project", "model", "member", "provider", "billed_to", "route"].flatMap((x) => (q.get(x) ? [`${x}=${q.get(x)}`] : [])).join("&");
  const { groups, other, total, count } = shownOf(by, measure, days, only, Number(q.get("top")));
  const steps = Array.from({ length: days }, (_, i) => new Date(Date.parse(from) + i * DAY).toISOString().slice(0, 10));
  const summed = (r: Row, part = 1) => ({
    requests: Math.round(r.requests * part),
    errors: Math.round(r.errors * part),
    input_tokens: Math.round(r.tokens * part),
    output_tokens: 0,
    cache_read_tokens: 0,
    cache_write_tokens: 0,
    cost: (r.cost * part).toFixed(2),
    tool_calls: null,
  });
  // Every other group has nothing on the first days, so a step has fewer rows than the period.
  const course = (r: Row) => {
    const on = r.requests % 2 ? 0 : Math.floor(days / 2);
    const of = (v: number) => steps.map((_, i) => (i === on ? v : 0));
    const s = summed(r);
    return {
      requests: of(s.requests),
      errors: of(s.errors),
      input_tokens: of(s.input_tokens),
      output_tokens: of(0),
      cache_read_tokens: of(0),
      cache_write_tokens: of(0),
      cost: of(Number(s.cost)).map(String),
      tool_calls: null,
    };
  };
  const part = (r: Row) => ({
    key: r.key,
    name: null,
    sum: summed(r),
    compared: summed(r),
    before: summed(r, r.requests % 3 ? 0.5 : 2),
    change: null,
    steps: course(r),
    steps_before: course(r),
    answer_time: q.get("times") && r.key !== null ? { requests: r.requests, median_ms: r.requests * 10, p95_ms: r.requests * 20 } : null,
  });
  const full = (r: Row) => ({
    ...part(r),
    groups: q.get("then") ? [{ ...part(r), key: "openai/gpt" }] : null,
    other: null,
    groups_total: q.get("then") ? 1 : null,
  });
  return {
    step: "day",
    time_zone: "UTC",
    time_zone_since: null,
    time_zone_before: null,
    from,
    to,
    before_from: from,
    before_to: to,
    before_counted: "whole",
    counted_since: "2020-01-01T00:00:00Z",
    compared_until: `${to}T00:00:00Z`,
    currency: "USD",
    steps,
    steps_before: steps,
    first_partial: false,
    last_partial: false,
    total: full(total),
    groups: groups.map(full),
    other: other ? part(other) : null,
    groups_total: count,
  };
}

const SPLITS: Record<string, { by: string; word: string }> = {
  "": { by: "project", word: "Projects" },
  models: { by: "model", word: "Models" },
  members: { by: "member", word: "Members" },
  providers: { by: "provider", word: "Providers" },
  "provider-keys": { by: "billed_to", word: "Provider keys" },
  apps: { by: "client", word: "Apps" },
  repositories: { by: "repository", word: "Repositories" },
  branches: { by: "branch", word: "Branches" },
  routes: { by: "route", word: "Routes" },
};
const HEADS: Record<Measure, string> = { cost: "Cost", requests: "Requests", tokens: "Tokens", errors: "Failed" };
const figure: Record<Measure, (r: Row) => string> = {
  cost: (r) => `$${r.cost.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`,
  requests: (r) => r.requests.toLocaleString("en-US"),
  tokens: (r) => Intl.NumberFormat("en-US", { notation: "compact", maximumSignificantDigits: 3 }).format(r.tokens),
  errors: (r) => r.errors.toLocaleString("en-US"),
};

interface Seen {
  heads: { text: string; sort: string | null; right: number }[];
  rows: { cells: string[]; rights: number[] }[];
  top: number;
  wide: number;
}
/** What the list shows, as it stands. */
const listOf = (tab: Page) =>
  tab.evaluate<Seen | null>(`(() => {
    const table = document.querySelector("main [role=grid], main [role=table]");
    if (!table) return null;
    const right = (e) => Math.round(e.getBoundingClientRect().right);
    const box = table.getBoundingClientRect();
    return {
      heads: [...table.querySelectorAll("[role=columnheader]")].map((h) => ({ text: h.textContent, sort: h.getAttribute("aria-sort"), right: right(h) })),
      rows: [...table.querySelectorAll("[data-row-index]")].map((r) => ({ cells: [...r.children].map((c) => c.textContent), rights: [...r.children].map(right) })),
      top: Math.round(box.top), wide: Math.round(box.width),
    };
  })()`);

/** What is wrong with a list that has come to rest at this address, or nothing. */
function wrongs(seen: Seen | null, address: string): string[] {
  const url = new URL(address);
  const { by, word } = SPLITS[url.pathname.split("/analytics")[1]?.slice(1) ?? ""] ?? { by: "", word: "" };
  const measure = (url.searchParams.get("metric") ?? "cost") as Measure;
  const days = { "7d": 7, "90d": 90 }[url.searchParams.get("period") ?? ""] ?? 30;
  const asked = JSON.parse(url.searchParams.get("only") ?? "{}") as Record<string, string>;
  const only = ["project", "model", "member", "provider", "billed_to", "route"].flatMap((x) => (asked[x] ? [`${x}=${asked[x]}`] : [])).join("&");
  if (!seen) return ["there is no list"];
  const out: string[] = [];
  const { groups, other } = shownOf(by, measure, days, only);
  const heads = seen.heads.map((h) => h.text);
  if (heads[0] !== word || heads[1] !== HEADS[measure]) out.push(`begins with ${heads.slice(0, 2).join(", ")} instead of ${word}, ${HEADS[measure]}`);
  const all = [...groups, ...(other ? [other] : [])];
  if (seen.rows.length !== all.length) out.push(`has ${seen.rows.length} rows of ${all.length} groups`);
  const at = (m: Measure) => heads.indexOf(HEADS[m]);
  const sorted = seen.heads.filter((h) => h.sort === "ascending" || h.sort === "descending");
  if (sorted.length !== 1) out.push(`is sorted by ${sorted.length} heads`);
  // Each row is the one of its group, whose requests no other has, with every figure under its own head.
  const left = new Set(all);
  seen.rows.forEach(({ cells, rights }, i) => {
    const row = [...left].find((r) => MEASURES.every((m) => at(m) < 0 || cells[at(m)] === figure[m](r)));
    if (!row) out.push(`row ${i + 1} is no group's: ${cells.join(" ")}`);
    else left.delete(row);
    if (row && (row === other) !== (i === seen.rows.length - 1 && !!other)) out.push(`the rest isn't last but row ${i + 1}`);
    const off = rights.findIndex((x, k) => Math.abs(x - (seen.heads[k]?.right ?? 0)) > 1);
    if (off >= 0 || rights.length !== heads.length) out.push(`row ${i + 1} doesn't stand under the heads`);
  });
  const by_ = MEASURES.find((m) => HEADS[m] === sorted[0]?.text);
  if (by_ && !out.length) {
    const values = seen.rows
      .slice(0, groups.length)
      .map(({ cells }) => groups.find((r) => MEASURES.every((m) => at(m) < 0 || cells[at(m)] === figure[m](r)))?.[by_] ?? 0);
    const way = sorted[0]?.sort === "descending" ? -1 : 1;
    if (values.some((v, i) => i > 0 && way * (v - (values[i - 1] ?? 0)) < 0))
      out.push(`isn't in the order its arrow says, ${sorted[0]?.text} ${sorted[0]?.sort}`);
  }
  return out;
}

const WORDS = Object.values(SPLITS).map((x) => x.word);

/** Where the list stands and all it says, or nothing where there is none. */
const placeOf = (tab: Page) =>
  tab.evaluate<string>(`(() => {
    const table = document.querySelector("main [role=grid], main [role=table]");
    if (!table) return "";
    const { x, y, width } = table.getBoundingClientRect();
    return [x, y, width].map(Math.round).join() + " " + table.textContent;
  })()`);

for (const width of [1440, 1000])
  test(`a list of Analytics is right after every switch, however quickly and in whatever order somebody switches, in a window of ${width}`, async ({
    browser,
    answers,
  }) => {
    // Every wait below has a limit of its own. All 60 switches together take WebKit one to two minutes, by the machine.
    test.setTimeout(240_000);
    const context = await browser.newContext({ viewport: { width, height: 900 }, reducedMotion: "reduce" });
    const tab = await context.newPage();
    tab.setDefaultTimeout(10_000);
    const found: string[] = [];
    tab.on("pageerror", (error) => found.push(`throws ${error.message}`));
    // The same choices from run to run; how long an answer takes is one of them.
    const [next, slow] = [series(20261230 + width), series(99)];
    const one = <T>(of: readonly T[]) => of[Math.floor(next() * of.length)] as T;
    await served(tab, answers);
    let onTheirWay = 0;
    await context.route(/\/usage\/split\?/, async (route) => {
      onTheirWay++;
      await new Promise((resolve) => setTimeout(resolve, slow() < 0.15 ? 500 : slow() * 120));
      await route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(answer(new URL(route.request().url()))) }).catch(() => {});
      onTheirWay--;
    });
    await tab.goto(`${ORIGIN}${org}/analytics?view=list`);
    await expect(tab.getByRole("columnheader").first()).toBeVisible({ timeout: 20_000 });

    const button = (name: string | RegExp) => tab.getByRole("button", { name, exact: true });
    const from = async (menu: string, item: string) => {
      await button(menu).click();
      await tab.getByRole("menuitem", { name: item, exact: true }).click();
    };
    const choices: (() => Promise<string>)[] = [
      async () => {
        const head = HEADS[one(MEASURES)];
        await tab.getByRole("radio", { name: head }).click();
        return head;
      },
      async () => {
        const word = one(WORDS);
        const shown = tab.getByRole("tab", { name: word, exact: true });
        if (await shown.count()) await shown.click();
        else await from("More", word);
        return word;
      },
      async () => {
        const period = one(["Last 7 days", "Last 30 days", "Last 90 days"]);
        await button(/^Last \d+ days$/).click();
        await tab.getByRole("option", { name: period }).click();
        return period;
      },
      async () => {
        await button(/^View as/).click();
        return "the board or the list";
      },
      async () => {
        const at = Math.floor(next() * 9);
        const head = tab.getByRole("columnheader").nth(at).getByRole("button");
        if (await head.count()) await head.click();
        return `the head ${at + 1}`;
      },
      async () => {
        const remove = button("Remove the Models filter");
        if (await remove.count()) {
          await remove.click();
          await expect(button("Add filter")).toBeVisible();
          return "without the filter";
        }
        await from("Add filter", "Models");
        await tab.getByRole("option").nth(2).click();
        // Two switches can come back to back. Wait for the chosen value on the chip, even while the figures are on their way.
        await expect(button(/^Models is /)).toBeVisible();
        return "a filter";
      },
    ];
    // Measures and splits are switched most.
    const often = [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 5];
    const chosen: string[] = [];
    const say = (what: string) => found.push(`${what}, after ${chosen.slice(-4).join(", ")} at ${tab.url().split("/analytics")[1] ?? ""}`);
    let last = { address: "", at: "" };
    for (let i = 0; i < 60; i++) {
      chosen.push(await (choices[one(often)] as () => Promise<string>)());
      // Often the next choice comes before the answer to this one.
      if (next() < 0.5) continue;
      // An address changes a moment after the press.
      await tab.waitForTimeout(60);
      if (!tab.url().includes("view=list")) continue;
      let wrong: string[] = [];
      for (const until = Date.now() + 5000; Date.now() < until; await tab.waitForTimeout(40)) if (!(wrong = wrongs(await listOf(tab), tab.url())).length) break;
      if (wrong.length) {
        say(`the list ${wrong.slice(0, 3).join("; ")}`);
        continue;
      }
      const before = await placeOf(tab);
      const [address, at] = [tab.url().replace(/[?&]metric=\w+/, ""), before.split(" ")[0] ?? ""];
      if (last.address === address && last.at !== at) say(`another measure moves the list from ${last.at} to ${at}`);
      last = { address, at };
      // It goes on to the chosen tab a frame after the tabs are drawn, and a busy machine takes a while for a frame.
      const kept = tab.waitForFunction("document.activeElement !== document.body", null, { timeout: 2000 });
      if (
        !(await kept.then(
          () => true,
          () => false,
        ))
      )
        say("the focus is lost");
      const bars = await tab.getByRole("slider", { name: "Point in time" }).boundingBox();
      if (!bars || i % 3) continue;
      // A list that is right already may still get an answer, such as the times to answer by which it is sorted now.
      while (onTheirWay) await tab.waitForTimeout(20);
      await tab.waitForTimeout(60);
      const still = await placeOf(tab);
      await tab.mouse.move(bars.x + bars.width / 3, bars.y + 20);
      await tab.mouse.move(bars.x + bars.width / 2, bars.y + 30);
      if ((await placeOf(tab)) !== still) say("the list changes under a pointer that only crosses the bars");
      await tab.mouse.move(2, 2);
    }
    expect(found).toEqual([]);
    await context.close();
  });

test("the name of a button at the window's edge keeps its distance from it", async ({ browser, answers }) => {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, reducedMotion: "reduce" });
  const tab = await context.newPage();
  await served(tab, answers);
  await tab.goto(`${ORIGIN}${org}/analytics?view=list`);
  await tab.getByRole("button", { name: "Add filter", exact: true }).hover();
  const name = tab.getByRole("tooltip");
  await expect(name).toHaveText("Add filter");
  const box = await name.boundingBox();
  // The page's card ends 8px before the window does, and the name as far before that.
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(1440 - 16);
  await context.close();
});
