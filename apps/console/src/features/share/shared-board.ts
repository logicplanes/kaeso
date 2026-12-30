import { formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { ReactNode } from "react";
import type { SharedGroup, SharedPart, SharedRow, SharedView, UsageSplitPart } from "~/api/generated/types";
import { dayIn } from "~/format/zone";
import type { CountedDays } from "~/kaeso/analytics/other-days";
import type { Money } from "~/format/currency";
import { daysBetween, shiftDay } from "~/format/period";
import { locale, t } from "~/i18n";
import { MEASURES, type Measure } from "~/kaeso/analytics/measures";
import { against, amount, course, movers, OTHERS, tones, type Split, type SplitGroup, type SplitSum } from "~/kaeso/analytics/split";
import { beforeName, changeText, stepNames } from "~/kaeso/analytics/words";
import type { TilesStripStep } from "~/kaeso/tiles/strip";
import type { TileField, TileGroup } from "~/kaeso/tiles/tiles";
import { breakdownsOf, countedAt, rowLabel } from "./shared-view";

type SplitSteps = SplitGroup["steps"];
/** A group of a shared split: a hidden one has its place in place of a name. */
export type Group = SharedPart & {
  /** The same as long as the page is open, whatever is hidden or asked anew. */
  id: string;
  groups: Group[];
  /** All that aren't listed, together: nobody in particular, so nothing is said of it. */
  rest?: true;
};

/** One way the page can be cut; one without `steps` has only sums: apps, and what a link from before doesn't tell the days of. */
export interface Cut {
  by: string;
  steps: boolean;
  groups: Group[];
}

/** The whole period, step by step and beside the one before. */
export interface Whole {
  /** Whose days they are, where they are counted by a split. */
  days?: CountedDays;
  total: SplitGroup;
  counted: Split["before_counted"];
  step: Split["step"];
  steps: { start: string; name: string; label: string; opens: boolean; partial: boolean }[];
  /** Whether the last step still counted when the numbers were read. */
  running: boolean;
  /** How long before the other period was, as a sentence takes it: "a week earlier". */
  ago: string;
}

export const capital = (s: string) => s.charAt(0).toLocaleUpperCase(locale()) + s.slice(1);

const PARTS = ["project", "model", "member", "key", "provider", "client"];
/** What a tile of a project or a model is made of. */
export const innerOf = (by: string) => (by === "project" ? "model" : "project");

const COUNTS = ["requests", "errors", "input_tokens", "output_tokens", "cache_read_tokens", "cache_write_tokens", "tool_calls"] as const;
type Counts<T> = Record<(typeof COUNTS)[number], T>;
type Counted = Counts<number> & { cost: string | null };

const counts = <T>(of: (k: (typeof COUNTS)[number]) => T) => Object.fromEntries(COUNTS.map((k) => [k, of(k)])) as Counts<T>;

const sumOf = (r: SharedRow | undefined): Counted => ({ ...counts((k) => r?.[k] ?? 0), cost: r?.converted_cost ?? null });

const priced = (sums: readonly Partial<SplitSum>[]) => sums.some((s) => s.cost != null);
const added = (sums: readonly SplitSum[]): SplitSum => ({
  ...counts((k) => sums.reduce((a, s) => a + (s[k] ?? 0), 0)),
  cost: priced(sums) ? String(sums.reduce((a, s) => a + Number(s.cost), 0)) : null,
});
const stepsOf = (sums: readonly Counted[]): SplitSteps => ({
  ...counts((k) => sums.map((s) => s[k])),
  cost: priced(sums) ? sums.map((s) => s.cost ?? "0") : null,
});

/**
 * Each group's id. Where the link leaves out the key it goes by its name or its place, and several may have one name; what one is
 * called is never the id of what goes by a key, nor of the rest.
 */
function idsOf(groups: readonly SharedPart[]): string[] {
  const seen = new Map<string, number>();
  return groups.map((g, i) => {
    const id = g.key ?? (g.name ? `name ${g.name}` : `#${g.number ?? `at ${i}`}`);
    const count = seen.get(id) ?? 0;
    seen.set(id, count + 1);
    return count ? `${id} \0${count}` : id;
  });
}
const groupsOf = (groups: readonly (SharedPart & Partial<SharedGroup>)[]): Group[] => {
  const ids = idsOf(groups);
  return groups.map((g, i) => ({
    ...g,
    id: String(ids[i]),
    groups: [...groupsOf(g.groups ?? []), ...restOf(g.other, t("kaeso.analytics.others", "Others"))],
  }));
};
const restOf = (other: UsageSplitPart | null | undefined, name: string): Group[] =>
  other ? [{ ...other, key: null, name, id: OTHERS, groups: [], rest: true }] : [];

const partOf = (r: SharedRow): SharedPart => ({
  key: r.key ?? null,
  name: r.name ?? null,
  number: r.number ?? null,
  sum: sumOf(r),
  compared: null,
  before: null,
  change: null,
  steps: stepsOf([]),
  steps_before: null,
});

const splitBy = (v: SharedView, by: string) => (v.splits ?? []).find((s) => s.by === by);

/** The ways a link's page can be cut, in the page's order; what the link leaves out isn't in its answer, so it is in none of them. */
export function cutsOf(v: SharedView): Cut[] {
  const rows = breakdownsOf(v);
  return PARTS.flatMap((by): Cut[] => {
    const split = splitBy(v, by);
    const found = rows.find((b) => b.by === by)?.rows ?? [];
    if (!split) return found.length > 0 ? [{ by, steps: false, groups: groupsOf(found.map(partOf)) }] : [];
    // The split also counts those used only in the period before, the breakdown only what this one has.
    const listed = split.groups.filter((g) => g.sum.requests > 0).length;
    const count = Math.max(1, found.length - listed);
    const groups = [
      ...groupsOf(split.groups),
      ...restOf(split.other, t("kaeso.share.otherCount", "{count, plural, one {# other} other {# others}}", { count })),
    ];
    return groups.length > 0 ? [{ by, steps: true, groups }] : [];
  });
}

/** What a group is called; a model without a name goes by its id, without the provider its mark shows. */
export function groupLabel(by: string, g: Pick<Group, "key" | "name" | "number" | "rest">): string {
  if (g.rest) return String(g.name);
  if (by === "model" && g.key && !g.name) return g.key.slice(g.key.indexOf("/") + 1);
  return rowLabel(by, { key: g.key, name: g.name, number: g.number } as SharedRow);
}

/** What was used in all, from any split; without one from the days alone, beside as many days before them. */
export function wholeOf(v: SharedView): Whole {
  const split = PARTS.map((by) => splitBy(v, by)).find((s) => s !== undefined);
  if (split) {
    const names = stepNames(split, split.steps);
    const running = !split.compared_until || dayIn(split.time_zone)(split.compared_until) <= split.to;
    const last = split.steps.length - 1;
    return {
      days: split,
      total: split.total,
      counted: split.before_counted,
      step: split.step,
      steps: split.steps.map((start, i) => ({
        start,
        ...(names[i] as (typeof names)[number]),
        partial: (i === 0 && split.first_partial) || (i === last && (running || split.last_partial)),
      })),
      running,
      ago: beforeName(split),
    };
  }
  const days = daysBetween(v.from, v.to);
  const at = (rows: SharedRow[], d: string) => sumOf(rows.find((r) => r.key === d));
  const now = days.map((d) => at(v.days, d));
  const before = days.map((d) => at(v.previous_days, shiftDay(d, -days.length)));
  const running = dayIn(v.time_zone)(countedAt(v)) <= v.to;
  const over = running ? days.length - 1 : days.length;
  const counted = v.previous_days.length > 0 && over > 0;
  const names = stepNames({ step: "day", time_zone: v.time_zone }, days);
  return {
    total: {
      ...partOf({} as SharedRow),
      sum: added(now),
      compared: counted ? added(now.slice(0, over)) : null,
      before: counted ? added(before.slice(0, over)) : null,
      steps: stepsOf(now),
      steps_before: stepsOf(before),
    },
    counted: counted ? "whole" : "none",
    step: "day",
    steps: days.map((start, i) => ({ start, ...(names[i] as (typeof names)[number]), partial: running && i === days.length - 1 })),
    running,
    ago: t("kaeso.share.daysBefore", "in the {days, plural, one {day} other {# days}} before", { days: days.length }),
  };
}

/** What a tile can be as large as; a link that shows no costs has none to choose. */
export const measuresOf = (v: SharedView): Measure[] => MEASURES.filter((m) => m !== "cost" || v.costs);

export const writer =
  (measure: Measure, money: Money) =>
  (v: number): string =>
    measure === "cost" ? money.period(v.toFixed(6)) : measure === "tokens" ? formatTokens(v) : formatNumber(v);

/** A change as a tile has it beside its value: "+16%", "new". */
export function changeOfGroup(g: SplitGroup, measure: Measure, counted: Split["before_counted"]): string | undefined {
  const change = against(g, measure, counted);
  if (change.kind === "new") return t("kaeso.analytics.new", "new");
  return change.kind === "changed" ? changeText(change.ratio) : undefined;
}

/**
 * The sentence beside the sum: what changed and, where one alone made more than half of it, who. Nothing for a group whose time
 * before isn't told.
 */
export function changeSentence(g: SplitGroup, whole: Whole, measure: Measure, makers: { by: string; groups: Group[] } | undefined): string | undefined {
  if (whole.counted !== "whole") return t("kaeso.share.noBefore", "Nothing before it to compare with");
  if (!g.compared || !g.before) return undefined;
  const change = against(g, measure, whole.counted);
  const { ago } = whole;
  // What there is may all be of today, which counts in no change.
  if (change.kind === "unknown" && amount(g.sum, measure) <= 0) return capital(t("kaeso.share.noneEither", "None {ago} either", { ago }));
  if (change.kind === "new" || change.kind === "unknown") return capital(t("kaeso.share.noneBefore", "None {ago}", { ago }));
  if (change.kind === "gone") return t("kaeso.share.goneNow", "None any more, unlike {ago}", { ago });
  if (Math.abs(change.ratio) < 0.005) return t("kaeso.share.same", "As much as {ago}", { ago });
  const said = t("kaeso.share.moreThan", "{share} {way, select, more {more} other {less}} than {ago}", {
    // From ten times on, a percentage is a number nobody reads as one.
    share: change.ratio >= 9 ? changeText(change.ratio) : formatPercent(Math.abs(change.ratio), 0),
    way: change.ratio > 0 ? "more" : "less",
    ago,
  });
  const [first] = makers && makers.groups.length > 1 ? movers(makers.groups, g, measure, whole.counted) : [];
  const who = first && (first.group as Group);
  if (!makers || !who || who.rest || Math.abs(first.by) <= Math.abs(change.by) / 2) return said;
  return t("kaeso.share.mostly", "{said}, mostly {name}", { said, name: groupLabel(makers.by, who) });
}

/** What a sum is, for somebody who has never heard of Kaeso or of tokens. */
export function measureSentence(measure: Measure, requests: number): string {
  if (measure === "cost")
    return t("kaeso.share.whatCost", "What the models' providers charged for {count, plural, one {# request} other {# requests}}", { count: requests });
  if (measure === "requests") return t("kaeso.share.whatRequests", "Questions apps and people sent to models");
  if (measure === "tokens") return t("kaeso.share.whatTokens", "Text read and written, in pieces of about four letters");
  return t("kaeso.share.whatFailed", "Requests that got no answer");
}

/** Why there is no board: the figure is 0, though there were requests. */
export function noneSentence(measure: Measure, sum: SplitSum, unpriced: number | null | undefined): string {
  if (measure === "tokens") return t("kaeso.share.noneRead", "No text was read or written.");
  if (measure !== "cost") return t("kaeso.share.noneFailed", "Every request was answered.");
  if (unpriced === 0) return t("kaeso.share.noneCharged", "Nothing was charged for these requests.");
  if (unpriced != null && unpriced >= sum.requests - sum.errors) return t("kaeso.share.nonePriced", "No price is known for these requests.");
  // Some were free and some have no price, or a snapshot from before doesn't say which.
  return t("kaeso.share.noneCounted", "No costs were counted for these requests.");
}

/** The board of a cut: a tile for each group, cut into its parts where the link says which project uses which model. */
export function tilesOf(
  cut: Cut,
  whole: Whole,
  measure: Measure,
  at: number | null,
  mark: (by: string, g: Group) => ReactNode,
  /** The group that has the whole board: only its own parts stand out against it. */
  open?: Group,
): { tiles: TileGroup[]; leads: boolean } {
  const seen = open ? [open] : cut.groups;
  const parted = seen.some((g) => g.groups.length > 0);
  const some = (parted ? seen.flatMap((g) => g.groups) : seen).filter((g) => !g.rest);
  const marked = tones(some, open && parted ? open : whole.total, measure, whole.counted);
  const inner = innerOf(cut.by);
  const field = (by: string, g: Group, id: string): TileField => ({
    id,
    label: groupLabel(by, g),
    mark: mark(by, g),
    value: amount(g.sum, measure),
    now: at === null ? undefined : course(g.steps, measure)[at],
    change: changeOfGroup(g, measure, whole.counted),
    tone: marked.get(g),
    course: course(g.steps, measure),
  });
  const tiles = cut.groups.map((g) => ({
    ...field(cut.by, g, g.id),
    fields: g.groups.map((part) => field(inner, part, part.id)).filter((f) => f.value > 0),
  }));
  return { tiles: tiles.filter((x) => x.value > 0), leads: [...marked.values()].includes("lead") };
}

/** The bars under the board. */
export function stripOf(g: SplitGroup, whole: Whole, measure: Measure): TilesStripStep[] {
  const now = course(g.steps, measure);
  const before = whole.counted === "none" ? [] : course(g.steps_before, measure);
  return now.length === 0
    ? []
    : whole.steps.map((s, i) => ({
        label: s.label,
        name: s.name,
        opens: s.opens,
        value: Number(now[i]),
        before: before[i],
        partial: s.partial,
        date: s.start,
      }));
}
