import type { Money } from "~/format/currency";
import { bucketAxisLabel, bucketLabel } from "~/format/buckets";
import { dayIn, timeIn } from "~/format/zone";
import { formatNumber, formatPercent } from "@logicplanes/kaeso-ui/format";
import { fullDayLabel } from "~/format/period";
import type { SplitBy } from "~/api/queries/usage-split";
import { t } from "~/i18n";
import type { Measure } from "./measures";
import type { Split } from "./split";

export function measureName(measure: Measure): string {
  switch (measure) {
    case "cost":
      return t("common.cost", "Cost");
    case "requests":
      return t("common.requests", "Requests");
    case "tokens":
      return t("common.tokens", "Tokens");
    case "errors":
      return t("kaeso.usage.failed", "Failed");
  }
}

export function splitName(by: SplitBy): string {
  switch (by) {
    case "project":
      return t("kaeso.analytics.projects", "Projects");
    case "model":
      return t("kaeso.analytics.models", "Models");
    case "member":
      return t("kaeso.analytics.members", "Members");
    case "key":
      return t("kaeso.analytics.keys", "Keys");
    case "provider":
      return t("kaeso.analytics.providers", "Providers");
    case "billed_to":
      return t("orgHome.providerKeys", "Provider keys");
    case "source":
      return t("kaeso.analytics.sources", "Sources");
    case "route":
      return t("kaeso.analytics.routes", "Routes");
    case "client":
      return t("kaeso.analytics.apps", "Apps");
    case "repository":
      return t("kaeso.analytics.repositories", "Repositories");
    case "branch":
      return t("kaeso.analytics.branches", "Branches");
    case "error_kind":
      return t("kaeso.analytics.failures", "Kinds of failure");
  }
}

/** The way back from one group to all of them. */
export function everyName(by: SplitBy): string {
  switch (by) {
    case "project":
      return t("kaeso.analytics.allProjects", "All projects");
    case "model":
      return t("kaeso.analytics.allModels", "All models");
    case "member":
      return t("kaeso.analytics.allMembers", "All members");
    case "key":
      return t("kaeso.analytics.allKeys", "All keys");
    case "provider":
      return t("kaeso.analytics.allProviders", "All providers");
    case "billed_to":
      return t("kaeso.analytics.allProviderKeys", "All provider keys");
    case "source":
      return t("kaeso.analytics.allSources", "All sources");
    case "route":
      return t("kaeso.analytics.allRoutes", "All routes");
    case "client":
      return t("kaeso.analytics.allApps", "All apps");
    case "repository":
      return t("kaeso.analytics.allRepositories", "All repositories");
    case "branch":
      return t("kaeso.analytics.allBranches", "All branches");
    case "error_kind":
      return t("kaeso.analytics.allFailures", "All kinds");
  }
}

const DAY_MS = 86_400_000;
const daysApart = (a: string, b: string) => Math.round((Date.parse(`${b}T00:00:00Z`) - Date.parse(`${a}T00:00:00Z`)) / DAY_MS);

/** What a period is held against, as it is said within a sentence: when that was, or with `than` what is more or less than it. */
export function beforeName({ step, from, before_from }: Pick<Split, "step" | "from" | "before_from">, than = false): string {
  if (step === "hour")
    return than
      ? t("kaeso.analytics.before.hoursThan", "the same hours a week earlier")
      : t("kaeso.analytics.before.hours", "in the same hours a week earlier");
  const weeks = Math.round(daysApart(before_from, from) / 7);
  const months = Number(from.slice(0, 4)) * 12 + Number(from.slice(5, 7)) - Number(before_from.slice(0, 4)) * 12 - Number(before_from.slice(5, 7));
  // 52 or 53 whole weeks are the year before, moved to the same weekday.
  if (weeks === 52 || weeks === 53 || (step === "month" && months % 12 === 0))
    return t("kaeso.analytics.before.years", "{count, plural, =1 {a year earlier} =2 {two years earlier} =3 {three years earlier} other {# years earlier}}", {
      count: Math.max(1, Math.round(months / 12)),
    });
  if (step === "month") return t("kaeso.analytics.before.months", "{count, plural, one {a month earlier} other {# months earlier}}", { count: months });
  return t(
    "kaeso.analytics.before.weeks",
    "{count, plural, =1 {a week earlier} =2 {two weeks earlier} =3 {three weeks earlier} =4 {four weeks earlier} =5 {five weeks earlier} =13 {thirteen weeks earlier} other {# weeks earlier}}",
    { count: weeks },
  );
}

// So many days have a label each; over a longer time the months do.
const DAYS_NAMED = 45;

/** The steps of a period: what stands under the strip, and in full where one is pointed at. January has its year. */
export function stepNames({ step, time_zone }: Pick<Split, "step" | "time_zone">, steps: readonly string[]): { label: string; name: string; opens: boolean }[] {
  const [day, time] = [dayIn(time_zone), timeIn(time_zone)];
  return steps.map((at, i) => {
    if (step === "hour") {
      return { label: time(at), name: t("kaeso.analytics.hour", "{day}, {time}", { day: fullDayLabel(day(at)), time: time(at) }), opens: false };
    }
    const name = bucketLabel(at, step, true);
    if (step === "day" && steps.length <= DAYS_NAMED) return { label: bucketAxisLabel(at, step), name, opens: false };
    const month = at.slice(0, 7);
    // The first step names its month only where it begins it.
    const begins = i === 0 ? Number(at.slice(8, 10)) <= 7 : steps[i - 1]?.slice(0, 7) !== month;
    return { label: begins ? bucketAxisLabel(`${month}-01`, "month") : "", name, opens: begins && month.endsWith("-01") };
  });
}

// From ten times on, a percentage is a number nobody reads as one.
const TIMES = 9;

/** How much more or less than before: "+16%", "−4.6%", "17×". */
export function changeText(ratio: number): string {
  if (ratio >= TIMES) return t("kaeso.analytics.times", "{count}×", { count: formatNumber(Math.round(ratio + 1)) });
  const size = Math.abs(ratio);
  // What reads as no change has no direction.
  if (size < 0.0005) return formatPercent(0, 0);
  return `${ratio > 0 ? "+" : "−"}${formatPercent(size, size > 0 && size < 0.1 ? 1 : 0)}`;
}

/** What one request costs: below one unit of the currency the first two digits that say something. */
export const unitCost = (money: Money, v: number): string => money.cost((v < 1 ? Number(v.toPrecision(2)) : v).toFixed(8));
