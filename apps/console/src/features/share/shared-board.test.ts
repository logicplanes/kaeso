import { describe, expect, it } from "vitest";
import type { SharedSplit, SharedView } from "~/api/generated/types";
import { sharedRow as row, sharedView as view } from "~/test/fixtures/share";
import {
  changeOfGroup,
  changeSentence,
  cutsOf,
  groupLabel,
  measuresOf,
  noneSentence,
  stripOf,
  tilesOf,
  wholeOf,
  type Cut,
  type Group,
  type Whole,
} from "./shared-board";
import type { Measure } from "~/kaeso/analytics/measures";
import { asShown, csvOf } from "./shared-view";

const sum = (requests: number, cost: string | null) => ({
  requests,
  errors: 1,
  input_tokens: requests,
  output_tokens: 0,
  cache_read_tokens: 0,
  cache_write_tokens: 0,
  cost,
  tool_calls: null,
});
/** A group over three days, the last of which still runs and counts in no change. */
function part(id: { key?: string; name?: string; number?: number }, now: number, was: number, cost = now) {
  const steps = (n: number, c: number | null) => ({
    requests: [n / 2, n / 2, 0],
    errors: [1, 0, 0],
    input_tokens: [n / 2, n / 2, 0],
    output_tokens: [0, 0, 0],
    cache_read_tokens: [0, 0, 0],
    cache_write_tokens: [0, 0, 0],
    cost: c === null ? null : [`${c / 2}`, `${c / 2}`, "0"],
    tool_calls: null,
  });
  return {
    key: id.key ?? null,
    name: id.name ?? null,
    number: id.number ?? null,
    sum: sum(now, `${cost}`),
    compared: sum(now, `${cost}`),
    before: sum(was, `${was}`),
    change: sum(now - was, `${cost - was}`),
    steps: steps(now, cost),
    steps_before: steps(was, was),
  };
}
const none = { groups: null, other: null, groups_total: null };
const split = (by: string, groups: object[], more: object = {}): SharedSplit =>
  ({
    by,
    step: "day",
    time_zone: "UTC",
    from: "2026-10-12",
    to: "2026-10-14",
    before_from: "2026-10-05",
    before_to: "2026-10-07",
    before_counted: "whole",
    counted_since: "2026-10-05T00:00:00Z",
    compared_until: "2026-10-14T00:00:00Z",
    currency: "USD",
    steps: ["2026-10-12", "2026-10-13", "2026-10-14"],
    steps_before: ["2026-10-05", "2026-10-06", "2026-10-07"],
    first_partial: false,
    last_partial: false,
    total: part({}, 150, 100),
    groups,
    other: null,
    groups_total: groups.length,
    ...more,
  }) as unknown as SharedSplit;

const GPT = { key: "openai/gpt-5.6", name: "GPT-5.6" };
const HOUSE = { key: "acme/house-model" };
/** What a preview answers: every name with its place, every cost and which project uses which model. */
const all = (): SharedView =>
  view({
    from: "2026-10-12",
    costs: true,
    metric: "cost",
    project: null,
    splits: [
      split("project", [
        { ...part({ name: "Secret plans", number: 1 }, 90, 40), groups: [part(GPT, 60, 20), part(HOUSE, 30, 20)], other: null, groups_total: 2 },
        { ...part({ name: "Checkout", number: 2 }, 60, 60), groups: [part(GPT, 60, 60)], other: null, groups_total: 1 },
      ]),
      split("model", [
        {
          ...part(GPT, 120, 80),
          groups: [part({ name: "Secret plans", number: 1 }, 60, 20), part({ name: "Checkout", number: 2 }, 60, 60)],
          other: null,
          groups_total: 2,
        },
        { ...part(HOUSE, 30, 20), groups: [part({ name: "Secret plans", number: 1 }, 30, 20)], other: null, groups_total: 1 },
      ]),
      split("member", [{ ...part({ name: "Ada Okafor", number: 1 }, 150, 100), ...none }]),
    ],
    breakdowns: [
      {
        by: "project",
        rows: [
          row({ key: null, name: "Secret plans", number: 1, requests: 90, cost: "90" }),
          row({ key: null, name: "Checkout", number: 2, requests: 60, cost: "60" }),
        ],
      },
      { by: "member", rows: [row({ key: null, name: "Ada Okafor", number: 1, requests: 150, cost: "150" })] },
      { by: "client", rows: [row({ key: "claude-code", requests: 150, cost: "150" })] },
    ],
  });
const show = { costs: false, members: false, keys: false, projects: false, organization: false, parts: [] as string[] };
const board = (v: SharedView, by: string, at: number | null = null) => {
  const cut = cutsOf(v).find((c) => c.by === by) as Cut;
  return tilesOf(cut, wholeOf(v), measuresOf(v)[0] as Measure, at, () => null);
};
const words = (v: SharedView) =>
  JSON.stringify([cutsOf(v).map((c) => board(v, c.by)), changeSentence(wholeOf(v).total, wholeOf(v), "requests", cutsOf(v)[0]), csvOf(v)]);

describe("what a link leaves out is nowhere: not on the board, in the sentence or in the file", () => {
  it("names a hidden project by its place, inside a model too", () => {
    const v = asShown(all(), { ...show, projects: true });
    expect(words(v)).not.toMatch(/Secret|Checkout/);
    expect(board(v, "project").tiles.map((x) => x.label)).toEqual(["Project 1", "Project 2"]);
    expect(board(v, "model").tiles[0]?.fields.map((x) => x.label)).toEqual(["Project 1", "Project 2"]);
    expect(changeSentence(wholeOf(v).total, wholeOf(v), "requests", cutsOf(v)[0])).toBe("50% more than a week earlier, mostly Project 1");
  });

  it("has no cost, and nothing sized, ordered or marked by one", () => {
    const priced = all();
    const free = asShown(priced, { ...show, costs: true });
    expect(measuresOf(priced)[0]).toBe("cost");
    expect(measuresOf(free)).toEqual(["requests", "tokens", "errors"]);
    const costs: unknown[] = [];
    JSON.stringify([free.splits, free.breakdowns, free.days], (k: string, v: unknown) => {
      if (/cost/.test(k) && v !== null) costs.push(v);
      return v;
    });
    expect(costs).toEqual([]);
    expect(csvOf(free)).not.toContain("cost");
  });

  it("takes the costs out of what isn't listed, and leaves it alone where they show", () => {
    const v = view({ costs: true, splits: [split("member", [], { other: part({}, 9, 9) })] });
    expect(asShown(v, show).splits[0]?.other?.sum.cost).toBe("9");
    expect(asShown(v, { ...show, costs: true }).splits[0]?.other?.sum.cost).toBeNull();
  });

  it("takes the costs out of a split that had nothing before it too", () => {
    const bare = { ...part({ name: "Checkout", number: 1 }, 9, 9), compared: null, before: null, change: null, steps_before: null, ...none };
    const v = asShown(view({ costs: true, splits: [split("member", [bare])] }), { ...show, costs: true });
    expect(v.splits[0]?.groups[0]).toMatchObject({ before: null, steps_before: null, sum: { cost: null } });
  });

  it("shows members on the board, on paper and in the file, or in none of them", () => {
    const v = asShown(all(), { ...show, parts: ["member"] });
    expect(cutsOf(all()).map((c) => c.by)).toContain("member");
    expect(csvOf(all())).toContain("Ada Okafor");
    // The tabs, the tables of the sheet and the rows of the file all come from these.
    expect(cutsOf(v).map((c) => c.by)).toEqual(["project", "model", "client"]);
    expect(words(v)).not.toContain("Ada");
  });

  it("says which project uses which model only with both on", () => {
    const pairs = (v: SharedView) => cutsOf(v).some((c) => c.groups.some((g) => g.groups?.length));
    expect(pairs(asShown(all(), show))).toBe(true);
    for (const off of ["project", "model"]) {
      const v = asShown(all(), { ...show, parts: [off] });
      expect(pairs(v)).toBe(false);
      expect(v.splits.every((s) => s.groups.every((g) => !g.groups && !g.other && !g.groups_total))).toBe(true);
    }
    expect(asShown(all(), { ...show, parts: ["provider"] }).breakdowns.map((b) => b.by)).toEqual(["project", "member", "client"]);
  });
});

describe("the board", () => {
  it("cuts a project into its models, and shows a day's values at that day", () => {
    const { tiles, leads } = board(all(), "project");
    expect(tiles.map((x) => [x.label, x.value, x.change])).toEqual([
      ["Secret plans", 90, "+125%"],
      ["Checkout", 60, "0%"],
    ]);
    expect(tiles[0]?.fields.map((x) => [x.label, x.value, x.tone])).toEqual([
      ["GPT-5.6", 60, "lead"],
      ["house-model", 30, undefined],
    ]);
    expect(leads).toBe(true);
    expect(board(all(), "project", 1).tiles[0]).toMatchObject({ value: 90, now: 45 });
  });

  it("adds what isn't listed as one tile, so the tiles come to the sum", () => {
    const v = view({ splits: [split("model", [{ ...part(GPT, 100, 80), ...none }], { other: part({}, 50, 20), groups_total: 4 })] });
    expect(board(v, "model").tiles.map((x) => [x.label, x.value])).toEqual([
      ["GPT-5.6", 100],
      ["1 other", 50],
    ]);
    const inner = view({
      splits: [split("project", [{ ...part({ name: "Checkout" }, 100, 80), groups: [part(GPT, 60, 60)], other: part({}, 40, 20), groups_total: 2 }])],
    });
    expect(board(inner, "project").tiles[0]?.fields.map((x) => x.label)).toEqual(["GPT-5.6", "Others"]);
    // What isn't listed has no parts to tell of.
    const both = { ...inner, splits: inner.splits.map((x) => ({ ...x, other: part({}, 9, 9) as never, groups_total: 3 })) };
    expect(board(both, "project").tiles.map((x) => [x.label, x.fields.length])).toEqual([
      ["Checkout", 2],
      ["1 other", 0],
    ]);
  });

  it("shows apps and a snapshot from before without days of their own", () => {
    const v = all();
    expect(board(v, "client").tiles[0]).toMatchObject({ label: "Claude Code", value: 150, course: [], change: undefined });
    expect(board(v, "client", 1).tiles[0]?.now).toBeUndefined();
    const before = { ...v, splits: [] };
    expect(cutsOf(before).map((c) => c.by)).toEqual(["project", "member", "client"]);
    expect(cutsOf({ ...v, splits: [split("project", [])] }).map((c) => c.by)).toEqual(["member", "client"]);
    // A gateway from before sends none at all.
    expect(cutsOf({ ...v, splits: undefined as never })).toHaveLength(3);
  });

  it("keeps groups of one name apart, also from the rest, however the link names them", () => {
    const groups = [{ name: "Test" }, { name: "Test" }, { name: "others" }, { number: 4 }, { number: 5 }].map((id) => ({ ...part(id, 10, 5), ...none }));
    const cut = cutsOf(view({ splits: [split("member", groups, { other: part({}, 5, 5), groups_total: 9 })] })).find((c) => c.by === "member");
    expect(cut?.groups.map((g) => g.name)).toEqual(["Test", "Test", "others", null, null, "1 other"]);
    expect(new Set(cut?.groups.map((g) => g.id)).size).toBe(6);
  });

  it("calls a model without a name by its id, without the provider", () => {
    expect(groupLabel("model", { key: "acme/house/model", name: null, number: null })).toBe("house/model");
    expect(groupLabel("model", { key: null, name: "2 others", number: null, rest: true })).toBe("2 others");
  });
});

describe("the sentence where a figure is 0", () => {
  it("speaks of the figure one looks at, and of refusals as nothing that could have a price", () => {
    expect(noneSentence("tokens", sum(9, "0"), 0)).toBe("No text was read or written.");
    expect(noneSentence("errors", sum(9, "0"), 0)).toBe("Every request was answered.");
    expect(noneSentence("cost", { ...sum(9, "0"), errors: 4 }, 5)).toBe("No price is known for these requests.");
  });
});

describe("the sentence beside the sum", () => {
  const whole = (more: Partial<Whole> = {}): Whole => ({ ...wholeOf(all()), ...more });
  const group = (now: number, was: number) => part({ name: "x" }, now, was) as unknown as Group;

  it("says more, less and as much, and what isn't there to compare", () => {
    const said = (now: number, was: number, more = {}) => changeSentence(group(now, was), whole(more), "requests", undefined);
    expect(said(116, 100)).toBe("16% more than a week earlier");
    expect(said(90, 100)).toBe("10% less than a week earlier");
    expect(said(1200, 100)).toBe("12× more than a week earlier");
    expect(said(100, 100)).toBe("As much as a week earlier");
    expect(said(100.4, 100)).toBe("As much as a week earlier");
    expect(said(5, 0)).toBe("None a week earlier");
    expect(said(0, 5)).toBe("None any more, unlike a week earlier");
    expect(said(0, 0)).toBe("None a week earlier either");
    const today = { ...group(0, 0), sum: group(9, 0).sum };
    expect(changeSentence(today, whole(), "requests", undefined)).toBe("None a week earlier");
    expect(said(5, 5, { counted: "part" })).toBe("Nothing before it to compare with");
  });

  it("names who made the difference only where one alone made more than half of it", () => {
    const makers = (...groups: Group[]) => ({ by: "project", groups });
    const total = group(150, 100);
    const said = (...groups: Group[]) => changeSentence(total, whole(), "requests", makers(...groups));
    expect(said(part({ name: "Checkout" }, 66, 40) as never, part({ name: "Search" }, 84, 60) as never)).toMatch(/, mostly Checkout$/);
    expect(said(part({ name: "Checkout" }, 65, 40) as never, part({ name: "Search" }, 85, 60) as never)).toBe("50% more than a week earlier");
    expect(said({ ...part({ name: "3 others" }, 100, 40), rest: true } as never, part({ name: "Search" }, 50, 60) as never)).toBe(
      "50% more than a week earlier",
    );
  });

  it("writes a tile's change short", () => {
    const short = (now: number, was: number) => changeOfGroup(group(now, was), "requests", "whole");
    expect([short(116, 100), short(80, 100), short(5, 0), short(0, 5), short(1000, 100), short(100, 100)]).toEqual([
      "+16%",
      "−20%",
      "new",
      undefined,
      "10×",
      "0%",
    ]);
  });
});

describe("the days under the board", () => {
  it("stand beside the same days a week earlier, and the last one still runs on a live page", () => {
    const whole = wholeOf(all());
    const strip = stripOf(whole.total, whole, "requests");
    expect(strip.map((s) => [s.label, s.value, s.before, s.partial])).toEqual([
      ["12 Oct", 75, 50, false],
      ["13 Oct", 75, 50, false],
      ["14 Oct", 0, 0, true],
    ]);
    expect(strip[0]?.name).toBe("12 Oct 2026");
    // A snapshot taken during its last day keeps that day unfinished; one of days that were over doesn't.
    expect(wholeOf({ ...all(), live: false }).steps.at(-1)?.partial).toBe(true);
    const over = { ...all(), splits: all().splits.map((x) => ({ ...x, compared_until: "2026-10-15T00:00:00Z" })) };
    expect(wholeOf(over).steps.some((s) => s.partial)).toBe(false);
    const cut = { ...all(), splits: over.splits.map((x) => ({ ...x, first_partial: true, last_partial: true })) };
    expect(wholeOf(cut).steps.map((s) => s.partial)).toEqual([true, false, true]);
  });

  it("come from the days alone where a link has no parts", () => {
    const v = view({
      splits: [],
      breakdowns: [],
      costs: true,
      days: [row({ key: "2026-10-13", requests: 80, cost: "8" }), row({ cost: "2" })],
      previous_days: [row({ key: "2026-10-11", requests: 40, cost: "4" })],
    });
    const whole = wholeOf(v);
    expect(whole).toMatchObject({ counted: "whole", ago: "in the 2 days before" });
    expect(changeSentence(whole.total, whole, "requests", undefined)).toBe("100% more than in the 2 days before");
    expect(stripOf(whole.total, whole, "cost").map((s) => s.value)).toEqual([8, 2]);
    // Numbers taken once the days were over compare all of them.
    const over = wholeOf({ ...v, live: false, as_of: "2026-10-20T09:00:00Z" });
    expect(over.total.compared?.requests).toBe(v.days.reduce((a, d) => a + d.requests, 0));
    const alone = wholeOf({ ...v, previous_days: [], costs: false, days: [row({ key: "2026-10-13" })] });
    expect(alone.counted).toBe("none");
    expect(stripOf(alone.total, alone, "requests")[0]?.before).toBeUndefined();
  });
});
