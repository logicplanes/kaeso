import type { GroupBy } from "~/api/queries/usage";
import { periodSearch, type PeriodSearch } from "~/format/period-search";
import type { Dimension, MetricId } from "./metrics";

export const PROJECT_DIMENSIONS = ["models", "keys", "members"] as const;
export const PROJECT_VIEWS = ["reliability", "efficiency", ...PROJECT_DIMENSIONS, "breakdown"] as const;
export type ProjectView = (typeof PROJECT_VIEWS)[number];
export const ORG_DIMENSIONS = ["projects", "models", "members"] as const;
export const ORG_VIEWS = ["reliability", "efficiency", ...ORG_DIMENSIONS, "provider-keys"] as const;
export type OrgView = (typeof ORG_VIEWS)[number];

export type AnalyticsSearch = PeriodSearch & {
  by?: "day" | "route" | "source" | TimelineBy;
  metric?: MetricId;
};
/** The breakdowns read from the hourly timeline, which covers at most 62 days of the request log. */
export const TIMELINE_BY = ["client", "repository", "branch"] as const;
export type TimelineBy = (typeof TIMELINE_BY)[number];
/** The grouping a view reads beside those every view does: its own, or the one a breakdown is by. */
export const ownGrouping = (dim: Dimension | undefined, view: string | undefined, by: AnalyticsSearch["by"]): GroupBy | undefined =>
  dim ?? (view === "provider-keys" ? "billed_to" : view === "breakdown" && by && !isTimelineBy(by) ? by : undefined);

const PROJECT_MOVED: Record<string, ProjectView> = { model: "models", key: "keys", member: "members" };
const ORG_MOVED: Record<string, OrgView> = { project: "projects", model: "models", member: "members" };

/** Where a breakdown's address leads whose grouping has a view of its own; `by` as the address has it. An old address goes on working. */
export const movedProjectView = (view: string, by: unknown): ProjectView | undefined => (view === "breakdown" ? PROJECT_MOVED[String(by)] : undefined);
/** An organization's breakdown had one grouping without a view, by the key that paid, which is a view now too. */
export const movedOrgView = (view: string, by: unknown): OrgView | undefined => (view === "breakdown" ? (ORG_MOVED[String(by)] ?? "provider-keys") : undefined);

export const isTimelineBy = (by: string | undefined): by is TimelineBy => TIMELINE_BY.some((b) => b === by);
export type OrgAnalyticsSearch = PeriodSearch & { metric?: MetricId };

const PROJECT_BY = ["day", "route", ...TIMELINE_BY, "source"] as const;
const SEARCHED = ["requests", "tokens", "cost", "errors", "tools"] as const;

export function analyticsSearch(s: Record<string, unknown>): AnalyticsSearch {
  const by = PROJECT_BY.find((b) => b === s.by);
  const metric = SEARCHED.find((m) => m === s.metric);
  return { ...periodSearch(s), ...(by ? { by } : {}), ...(metric ? { metric } : {}) };
}

export function orgAnalyticsSearch(s: Record<string, unknown>): OrgAnalyticsSearch {
  const metric = SEARCHED.find((m) => m === s.metric);
  return { ...periodSearch(s), ...(metric ? { metric } : {}) };
}
