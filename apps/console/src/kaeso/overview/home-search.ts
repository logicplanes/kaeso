// Loaded with the routes' addresses, before any page: only what reads an address stands here.
export const WINDOWS = { "7d": 7, "14d": 14, "30d": 30 } as const;
export type Window = keyof typeof WINDOWS;
const HOME_METRICS = ["requests", "tokens", "cost", "errors"] as const;
export type HomeMetric = (typeof HOME_METRICS)[number];

/** An overview's period and figure, as its address names them. */
export interface HomeSearch {
  period?: Window;
  metric?: HomeMetric;
}

export function homeSearch(s: Record<string, unknown>): HomeSearch {
  const period = (Object.keys(WINDOWS) as Window[]).find((w) => w === s.period);
  const metric = HOME_METRICS.find((m) => m === s.metric);
  return { ...(period ? { period } : {}), ...(metric ? { metric } : {}) };
}
