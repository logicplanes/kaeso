import type { Overview, OverviewNeed, OverviewUsed } from "~/api/generated/types";
import { PROJECT } from "../fixtures";

export const usedIn = (requests: number, errors = 0, cost: string | null = (requests / 100).toFixed(2)): OverviewUsed => ({
  requests,
  errors,
  tokens: requests * 1000,
  cost,
});
const hours = (values: number[], failed: number[] = []) => ({
  requests: values,
  errors: values.map((_, i) => failed[i] ?? 0),
  tokens: values.map((v) => v * 1000),
  cost: values.map((v) => (v / 100).toFixed(2)),
});

/** One thing that waits for somebody in the first project, as the gateway names it. */
export const need = (what: { kind: OverviewNeed["kind"] } & Record<string, unknown>): OverviewNeed =>
  ({ urgency: "waiting", since: null, due: null, projects: [PROJECT], projects_total: 1, right: null, can_act: true, ...what }) as unknown as OverviewNeed;

/** How the organization does on 15 October 2026 at noon, a Thursday: 400 requests, a tenth more than usual. */
export function overview(over: { [K in keyof Overview]?: Partial<Overview[K]> | null } = {}): Overview {
  const quarters = Array.from({ length: 49 }, (_, i) => usedIn(i < 48 ? 8 : 16, i === 40 ? 4 : 0));
  const day = {
    day: "2026-10-15",
    starts_at: "2026-10-15T00:00:00Z",
    ends_at: "2026-10-16T00:00:00Z",
    so_far: usedIn(400, 4),
    quarters,
    usual: { basis: "weekday", days: ["2026-10-08"], by_now: usedIn(360, 2), whole_day: usedIn(700, 4), quarters: Array.from({ length: 96 }, () => usedIn(7)) },
    projects: [
      { project_id: PROJECT, so_far: usedIn(300, 4), usual_by_now: null, hours: hours(Array<number>(13).fill(23), [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4]) },
      { project_id: "proj_support", so_far: usedIn(100), usual_by_now: null, hours: hours(Array<number>(13).fill(8)) },
    ],
    projects_total: 2,
    models: [],
    models_total: 0,
    answer_time: null,
  };
  const month = {
    requests: 6000,
    projected_requests: 12400,
    cost: "60",
    projected_cost: "124",
    days: Array.from({ length: 15 }, (_, i) => ({ day: `2026-10-${String(i + 1).padStart(2, "0")}`, requests: 400, cost: "4" })),
    budget: null,
  };
  const { today, month: m, needs, ...rest } = over;
  return {
    at: "2026-10-15T12:00:00Z",
    time_zone: "UTC",
    currency: "USD",
    ...rest,
    today: today === null ? null : { ...day, ...today },
    month: m === null ? null : { ...month, ...m },
    needs: { data: [], total: needs?.data?.length ?? 0, missing: [], ...needs },
  } as unknown as Overview;
}
