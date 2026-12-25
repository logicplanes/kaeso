import type { GroupBy } from "~/api/queries/usage";
import type { OrgBreakdown } from "~/features/org-home/org-usage-breakdown";
import { periodSearch, type PeriodSearch } from "~/format/period-search";
import type { Dimension, MetricId } from "./metrics";

export const PROJECT_DIMENSIONS = ["models", "keys", "members"] as const;
export const PROJECT_VIEWS = ["reliability", "efficiency", ...PROJECT_DIMENSIONS, "breakdown"] as const;
export type ProjectView = (typeof PROJECT_VIEWS)[number];
export const ORG_DIMENSIONS = ["projects", "models", "members"] as const;
export const ORG_VIEWS = ["reliability", "efficiency", ...ORG_DIMENSIONS, "breakdown"] as const;
export type OrgView = (typeof ORG_VIEWS)[number];

export type AnalyticsSearch = PeriodSearch & {
  by?: Exclude<GroupBy, "project" | "week" | "month" | "billed_to"> | TimelineBy;
  metric?: MetricId;
};
/** The breakdowns read from the hourly timeline, which covers at most 62 days of the request log. */
export const TIMELINE_BY = ["client", "repository", "branch"] as const;
export type TimelineBy = (typeof TIMELINE_BY)[number];
/** The grouping a view reads beside those every view does: its own, or the one a breakdown is by. */
export const ownGrouping = (dim: Dimension | undefined, view: string | undefined, by: AnalyticsSearch["by"] | OrgAnalyticsSearch["by"]): GroupBy | undefined =>
  dim ?? (view === "breakdown" && by && !isTimelineBy(by) ? by : undefined);

export const isTimelineBy = (by: string | undefined): by is TimelineBy => TIMELINE_BY.some((b) => b === by);
export type OrgAnalyticsSearch = PeriodSearch & { by?: OrgBreakdown; metric?: MetricId };

const PROJECT_BY = ["day", "model", "key", "member", "route", ...TIMELINE_BY, "source"] as const;
const ORG_BY = ["project", "model", "member", "billed_to"] as const;
const SEARCHED = ["requests", "tokens", "cost", "errors", "tools"] as const;

export function analyticsSearch(s: Record<string, unknown>): AnalyticsSearch {
  const by = PROJECT_BY.find((b) => b === s.by);
  const metric = SEARCHED.find((m) => m === s.metric);
  return { ...periodSearch(s), ...(by ? { by } : {}), ...(metric ? { metric } : {}) };
}

export function orgAnalyticsSearch(s: Record<string, unknown>): OrgAnalyticsSearch {
  const by = ORG_BY.find((b) => b === s.by);
  const metric = SEARCHED.find((m) => m === s.metric);
  return { ...periodSearch(s), ...(by ? { by } : {}), ...(metric ? { metric } : {}) };
}
