import type { OverviewMonth } from "~/api/generated/types";

// Before so many days a month says nothing about where it leads.
const DAYS_TO_TELL = 3;

export interface MonthDrawn {
  /** What the month had by the end of each day, from the first with any use; the rest up to its last day as it is expected. */
  sums: readonly number[];
  /** How many of them have been. */
  past: number;
  /** The day of the month the first one is. */
  first: number;
  /** Used so far. */
  used: number;
  /** Where the month leads, or nothing while too few days tell. */
  end: number | undefined;
  /** The month's budget in the currency of the rest; nothing where it is in another one and what it stands for isn't known. */
  budget: number | undefined;
  /** Whether the budget is used up already. */
  gone: boolean;
  /** The day of the month the budget will be used up, where that is before the month ends. */
  lastsUntil: number | undefined;
  /** The value at the tile's top. */
  top: number;
}

/** What one of the budget's own currency is in the organization's: the month's cost is known in both, which is the rate it was counted at. */
function rateOf({ budget, cost }: OverviewMonth, currency: string): number | undefined {
  if (budget?.currency === currency) return 1;
  const [ours, theirs] = [Number(cost ?? 0), Number(budget?.used ?? 0)];
  return ours > 0 && theirs > 0 ? ours / theirs : undefined;
}

/** A month as a stair: in money, or in requests for who may not see costs. `day` is how much of today is over, from 0 to 1. */
export function monthOf(month: OverviewMonth, inMoney: boolean, day: number, currency: string): MonthDrawn {
  const of = (d: OverviewMonth["days"][number]) => (inMoney ? Number(d.cost ?? 0) : d.requests);
  const today = month.days.at(-1)!.day;
  const [y = 1970, m = 1] = today.split("-").map(Number);
  const length = new Date(Date.UTC(y, m, 0)).getUTCDate();
  const begun = Math.max(
    0,
    month.days.findIndex((d) => of(d) > 0),
  );
  let sum = 0;
  const spent = month.days.slice(begun).map((d) => (sum += of(d)));
  const used = inMoney ? Number(month.cost ?? 0) : month.requests;
  const projected = inMoney ? (month.projected_cost == null ? undefined : Number(month.projected_cost)) : (month.projected_requests ?? undefined);
  const end = projected !== undefined && spent.length - 1 + day >= DAYS_TO_TELL ? Math.max(projected, used) : undefined;
  const rate = inMoney && month.budget ? rateOf(month, currency) : undefined;
  const budget = rate && Number(month.budget?.amount) * rate;
  const ahead = length - begun - spent.length;
  // Today still grows too, so it takes its part of what is to come.
  const daily = end === undefined ? 0 : (end - used) / Math.max(1 - day + ahead, 1e-9);
  const coming = end === undefined ? [] : Array.from({ length: ahead }, (_, i) => used + daily * (1 - day + i + 1));
  const left = budget === undefined || daily <= 0 ? Infinity : (budget - used) / daily;
  const gone = budget !== undefined && used >= budget;
  const over = !gone && budget !== undefined && end !== undefined && end > budget;
  return {
    sums: [...spent, ...coming],
    past: spent.length,
    first: begun + 1,
    used,
    end,
    budget,
    gone,
    lastsUntil: over ? Math.min(length, begun + spent.length + Math.max(0, Math.floor(left + day))) : undefined,
    top: Math.max(budget ?? 0, budget === undefined ? (end === undefined ? used * 2.4 : end * 1.06) : (end ?? used), 1e-9),
  };
}
