import type { UsageSplit, UsageSplitGroup, UsageSplitPart, UsageSplitSum } from "~/api/generated/types";

const summed = (requests: number, errors: number, cost: number | null): UsageSplitSum => ({
  requests,
  errors,
  input_tokens: requests * 10,
  output_tokens: requests * 5,
  cache_read_tokens: requests * 30,
  cache_write_tokens: 0,
  cost: cost === null ? null : cost.toFixed(2),
  tool_calls: null,
});

interface Counted {
  key: string;
  name?: string;
  requests?: number;
  errors?: number;
  cost?: number | null;
  /** The cost of the days before; as many requests as now, unless there was nothing. */
  before?: number;
}

/** A group with everything on the last day but one, so the running day has nothing. */
export function part({ key, name, requests = 100, errors = 0, cost = 10, before = 5 }: Counted): UsageSplitPart {
  const now = summed(requests, errors, cost);
  const was = summed(before ? requests : 0, 0, cost === null ? null : before);
  const steps = (s: UsageSplitSum) => ({
    requests: [0, s.requests, 0],
    errors: [0, s.errors, 0],
    input_tokens: [0, s.input_tokens, 0],
    output_tokens: [0, s.output_tokens, 0],
    cache_read_tokens: [0, s.cache_read_tokens, 0],
    cache_write_tokens: [0, 0, 0],
    cost: s.cost == null ? null : ["0", s.cost, "0"],
    tool_calls: null,
  });
  return { key, name: name ?? null, sum: now, compared: now, before: was, change: null, steps: steps(now), steps_before: steps(was) };
}

/** What the gateway answers for 6 to 8 October 2026, the last of them still running, beside the week before. */
export function usageSplit(groups: (Counted & { groups?: Counted[] })[], over: Partial<UsageSplit> = {}): UsageSplit {
  const all = (of: (g: Counted) => number) => groups.reduce((a, g) => a + of(g), 0);
  const whole = part({
    key: "",
    requests: all((g) => g.requests ?? 100),
    errors: all((g) => g.errors ?? 0),
    cost: groups.some((g) => g.cost === null) ? null : all((g) => g.cost ?? 10),
    before: all((g) => g.before ?? 5),
  });
  const full = (p: UsageSplitPart, inner: UsageSplitPart[] | null): UsageSplitGroup => ({
    ...p,
    groups: inner,
    other: null,
    groups_total: inner?.length ?? null,
  });
  return {
    step: "day",
    time_zone: "UTC",
    time_zone_since: null,
    time_zone_before: null,
    from: "2026-10-06",
    to: "2026-10-08",
    before_from: "2026-09-29",
    before_to: "2026-10-01",
    before_counted: "whole",
    counted_since: "2026-01-01T00:00:00Z",
    compared_until: "2026-10-08T00:00:00Z",
    currency: "USD",
    steps: ["2026-10-06", "2026-10-07", "2026-10-08"],
    steps_before: ["2026-09-29", "2026-09-30", "2026-10-01"],
    first_partial: false,
    last_partial: true,
    total: { ...full(whole, null), key: null },
    groups: groups.map((g) => full(part(g), g.groups ? g.groups.map(part) : null)),
    other: null,
    groups_total: groups.length,
    ...over,
  } as UsageSplit;
}
