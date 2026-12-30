import type { UsageSplit as Split, UsageSplitGroup, UsageSplitPart, UsageSplitSteps as SplitSteps, UsageSplitSum as SplitSum } from "~/api/generated/types";
import { dayIn } from "~/format/zone";
import { daysBetween, shiftDay } from "~/format/period";
import { totalTokens } from "~/kaeso/tokens";
import type { Measure } from "./measures";

/** A group, one of its parts, or everything together: what they have in common. */
export type SplitGroup = UsageSplitPart | UsageSplitGroup;
export type { Split, SplitSum };

/** One of several values, or 0 beyond them. */
export const nth = (values: readonly number[], i: number): number => values[i] ?? 0;
/** The id of everything an answer doesn't list, as one: no name of anything in the data can hold its first character. */
export const OTHERS = "\0others";
/** What names a group; empty where it has no name of its own. */
export const keyOf = (group: SplitGroup): string => group.key ?? "";

/** What a group used of a measure. */
export const amount = (sum: SplitSum | null | undefined, measure: Measure): number =>
  !sum ? 0 : measure === "cost" ? Number(sum.cost ?? 0) : measure === "tokens" ? totalTokens(sum) : sum[measure];

/** The same for every step. */
export function course(steps: SplitSteps | null | undefined, measure: Measure): number[] {
  if (!steps) return [];
  if (measure === "cost") return (steps.cost ?? steps.requests.map(() => "0")).map(Number);
  if (measure !== "tokens") return steps[measure];
  return steps.input_tokens.map((v, i) => v + nth(steps.output_tokens, i) + nth(steps.cache_read_tokens, i) + nth(steps.cache_write_tokens, i));
}

export type Against =
  /** Nothing is known of the time before, or too little of it was counted to say anything. */
  | { kind: "unknown" }
  | { kind: "new" }
  | { kind: "gone" }
  /** `ratio` is 0.16 for 16% more; `by` the same as an amount. */
  | { kind: "changed"; ratio: number; by: number };

/** A group against the period before, both over the days that are whole. */
export function against(group: SplitGroup, measure: Measure, counted: Split["before_counted"]): Against {
  if (counted !== "whole" || !group.compared || !group.before) return { kind: "unknown" };
  const [now, was] = [amount(group.compared, measure), amount(group.before, measure)];
  if (was <= 0) return now > 0 ? { kind: "new" } : { kind: "unknown" };
  return now <= 0 ? { kind: "gone" } : { kind: "changed", ratio: now / was - 1, by: now - was };
}

const COUNTS = ["requests", "errors", "input_tokens", "output_tokens", "cache_read_tokens", "cache_write_tokens"] as const;

/** All of them, or nothing where one isn't known. */
const allOf = <T>(some: readonly (T | null | undefined)[]): T[] | null => {
  const known = some.flatMap((x) => (x == null ? [] : [x]));
  return known.length < some.length ? null : known;
};

function added(sums: readonly SplitSum[]): SplitSum {
  const of = (key: (typeof COUNTS)[number]) => sums.reduce((a, s) => a + s[key], 0);
  const costs = allOf(sums.map((s) => s.cost));
  return {
    ...(Object.fromEntries(COUNTS.map((key) => [key, of(key)])) as Pick<SplitSum, (typeof COUNTS)[number]>),
    cost: costs && costs.reduce((a, c) => a + Number(c), 0).toFixed(12),
    tool_calls: null,
  };
}

function addedSteps(steps: readonly SplitSteps[], count: number): SplitSteps {
  const of = (lists: readonly (readonly number[])[]) => Array.from({ length: count }, (_, i) => lists.reduce((a, list) => a + nth(list, i), 0));
  const costs = allOf(steps.map((s) => s.cost));
  return {
    ...(Object.fromEntries(COUNTS.map((key) => [key, of(steps.map((s) => s[key]))])) as Pick<SplitSteps, (typeof COUNTS)[number]>),
    cost: costs && of(costs.map((c) => c.map(Number))).map((v) => v.toFixed(12)),
    tool_calls: null,
  };
}

/** Several groups as one, such as those too small for the board: every figure and step added up. */
export function together(groups: readonly SplitGroup[], count: number): SplitGroup {
  const [compared, before, stepsBefore] = [allOf(groups.map((g) => g.compared)), allOf(groups.map((g) => g.before)), allOf(groups.map((g) => g.steps_before))];
  return {
    key: null,
    name: null,
    change: null,
    sum: added(groups.map((g) => g.sum)),
    compared: compared && added(compared),
    before: before && added(before),
    steps: addedSteps(
      groups.map((g) => g.steps),
      count,
    ),
    steps_before: stepsBefore && addedSteps(stepsBefore, count),
  };
}

const NOTHING = { requests: 0, errors: 0, input_tokens: 0, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0, cost: null, tool_calls: null };

const stepOf = (steps: SplitSteps | null | undefined, at: number): SplitSum | null =>
  steps
    ? {
        ...(Object.fromEntries(COUNTS.map((key) => [key, nth(steps[key], at)])) as Pick<SplitSum, (typeof COUNTS)[number]>),
        cost: steps.cost?.[at] ?? null,
        tool_calls: null,
      }
    : null;

/** A group as it was in one step, or in the time before: every figure of it is of that. The step that runs is compared with nothing. */
export function seenAt(group: SplitGroup, at: number | null, before: boolean, running: boolean): SplitGroup {
  if (at === null && !before) return group;
  const sum = (at === null ? group.before : stepOf(before ? group.steps_before : group.steps, at)) ?? NOTHING;
  const was = at === null || before || (running && at === group.steps.requests.length - 1) ? null : stepOf(group.steps_before, at);
  return { ...group, sum, compared: was && sum, before: was, change: null, answer_time: null, cost_usd: null, unpriced: null, media: null };
}

/** The days of what is shown: of the period, of the time before as far as it is compared, or of one of their steps. */
export function daysShown(split: Split, at: number | null, before: boolean): { from: string; to: string } {
  const steps = before ? split.steps_before : split.steps;
  const [first, last] = before ? [split.before_from, split.before_to] : [split.from, split.to];
  // Hours are moments, days are written as such.
  const dayOf = (step: string | undefined) => (step && split.step === "hour" ? dayIn(split.time_zone)(step) : step);
  if (at === null) {
    if (!before || !split.compared_until || split.step === "hour") return { from: first, to: last };
    const left = daysBetween(dayIn(split.time_zone)(split.compared_until), split.to).length;
    return { from: first, to: shiftDay(last, -left) };
  }
  const start = dayOf(steps[at]) ?? first;
  const next = dayOf(steps[at + 1]);
  const to = split.step === "hour" || split.step === "day" ? start : next ? shiftDay(next, -1) : last;
  return { from: start < first ? first : start, to: to > last ? last : to };
}

const input = (s: SplitSum) => s.input_tokens + s.cache_read_tokens + s.cache_write_tokens;
/** A figure of a group for each of its requests or as a share; `null` where there is nothing it could be a share of. */
export const FACTS = {
  /** Per request with a known price; the cost holds no other. */
  unit: (s: SplitSum, unpriced = 0) => (s.requests > unpriced && s.cost != null ? Number(s.cost) / (s.requests - unpriced) : null),
  each: (s: SplitSum) => (s.requests ? totalTokens(s) / s.requests : null),
  cache: (s: SplitSum) => (input(s) ? s.cache_read_tokens / input(s) : null),
  rate: (s: SplitSum) => (s.requests ? s.errors / s.requests : null),
} as const;

// A full tile says "this grew": by a tenth at least, and by more than everything together did.
const GREW = 0.1;
const LEADS = 2;
const FASTER = 0.12;
const MATTERS = 0.03;
const FAILURES = 10;
const FAR_BEHIND = 0.45;

/** Whether a group grew clearly, by its own figure, which stands beside it, and not only against a whole that shrank. */
export function grew(group: SplitGroup, whole: SplitGroup, measure: Measure, counted: Split["before_counted"]): boolean {
  const [own, all] = [against(group, measure, counted), against(whole, measure, counted)];
  return own.kind === "new" || (own.kind === "changed" && own.ratio >= GREW && (all.kind !== "changed" || own.ratio > all.ratio));
}

/**
 * Which groups stand out against the whole they are part of: of those that grew, at most two that added most beyond its pace, and those that fell far
 * behind it. Where everything doubles, nothing stands out.
 */
export function tones(
  groups: readonly SplitGroup[],
  whole: SplitGroup,
  measure: Measure,
  counted: Split["before_counted"],
): Map<SplitGroup, "lead" | "behind"> {
  const out = new Map<SplitGroup, "lead" | "behind">();
  const all = against(whole, measure, counted);
  if (all.kind !== "changed") return out;
  const pace = 1 + all.ratio;
  const total = groups.reduce((a, g) => a + amount(g.compared, measure), 0);
  const beyond = (g: SplitGroup) => amount(g.compared, measure) - amount(g.before, measure) * pace;
  const faster = (g: SplitGroup) => {
    const was = amount(g.before, measure);
    return was > 0 ? amount(g.compared, measure) / was / pace - 1 : amount(g.compared, measure) > 0 ? 1 : 0;
  };
  groups
    .filter((g) => grew(g, whole, measure, counted) && faster(g) > FASTER && beyond(g) > total * MATTERS && (measure !== "errors" || beyond(g) >= FAILURES))
    .sort((a, b) => beyond(b) - beyond(a))
    .slice(0, LEADS)
    .forEach((g) => out.set(g, "lead"));
  for (const g of groups) if (!out.has(g) && faster(g) < -FAR_BEHIND) out.set(g, "behind");
  return out;
}

const MOST = 0.5;

/** The one step that makes the greater part of a rise, and by how much more than a usual step: the median of them all. */
export function standout(group: SplitGroup, measure: Measure, counted: Split["before_counted"], running: boolean): { step: number; by: number } | undefined {
  if (counted !== "whole") return undefined;
  const all = course(group.steps, measure);
  const steps = running ? all.slice(0, -1) : all;
  const rise = amount(group.compared, measure) - amount(group.before, measure);
  if (steps.length < 5 || rise <= 0) return undefined;
  const usual = nth(
    [...steps].sort((a, b) => a - b),
    Math.floor(steps.length / 2),
  );
  const step = steps.indexOf(Math.max(...steps));
  const by = nth(steps, step) - usual;
  return by > rise * MOST ? { step, by } : undefined;
}

const NAMED = 2;
const SAYS_SOMETHING = 0.08;

/** Who made the difference: the groups that moved the way the whole did, the largest first, none that hardly mattered. */
export function movers(
  groups: readonly SplitGroup[],
  whole: SplitGroup,
  measure: Measure,
  counted: Split["before_counted"],
): { group: SplitGroup; by: number }[] {
  if (counted !== "whole") return [];
  const all = amount(whole.compared, measure) - amount(whole.before, measure);
  return groups
    .map((group) => ({ group, by: amount(group.compared, measure) - amount(group.before, measure) }))
    .filter((m) => Math.sign(m.by) === Math.sign(all) && Math.abs(m.by) > Math.abs(all) * SAYS_SOMETHING)
    .sort((a, b) => Math.abs(b.by) - Math.abs(a.by))
    .slice(0, NAMED);
}
