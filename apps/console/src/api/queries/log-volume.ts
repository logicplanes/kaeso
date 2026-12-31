import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import { fresh } from "../fresh";
import { shiftDay } from "~/format/period";
import { dayEnd, dayKey, dayStart, hourStart } from "~/format/zone";
import { logsParams, type LogFilters } from "./logs";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
// The gateway counts by the hour for at most this many days.
const MAX_DAYS = 62;

export interface VolumeBucket {
  start: number;
  end: number;
  requests: number;
  errors: number;
}
export interface LogVolume {
  buckets: VolumeBucket[];
  size: number;
  /** Whether the last bar is still filling. */
  ongoing: boolean;
  requests: number;
  errors: number;
}

const COUNTED = ["range", "from", "to", "key", "member", "model", "provider", "source_id", "failed"];

/** The filters the counts take, or null when the list is narrowed by one they can't follow, so the two never disagree. */
export function volumeFilter(f: LogFilters) {
  const others = Object.entries(f).some(([k, v]) => v !== undefined && !COUNTED.includes(k));
  // The counts read what stands before a slash as the provider.
  if (others || (!f.provider && f.model?.includes("/"))) return null;
  return {
    ...(f.key ? { key: f.key } : {}),
    ...(f.member ? { member: f.member.replace(/^sa:/, "service_account:") } : {}),
    ...(f.model ? { model: f.provider ? `${f.provider}/${f.model}` : f.model } : f.provider ? { provider: f.provider } : {}),
    ...(f.source_id ? { source: f.source_id } : {}),
    ...(f.failed !== undefined ? { failed: f.failed } : {}),
  };
}

export function bucketSize(from: number, to: number): number {
  const span = to - from;
  return span <= 2 * HOUR ? 2 * MINUTE : span <= 2 * DAY ? HOUR : span <= 8 * DAY ? 4 * HOUR : DAY;
}

interface Span {
  start: number;
  end: number;
}

function evenSpans(from: number, to: number, size: number): Span[] {
  const spans: Span[] = [];
  for (let start = size < HOUR ? from - (from % size) : hourStart(from); start < to; start += size) spans.push({ start, end: start + size });
  return spans;
}

// Every day starts at its own midnight; the last part of a day takes the hour a clock change adds or drops.
function zoneSpans(from: number, to: number, size: number): Span[] {
  const spans: Span[] = [];
  const parts = DAY / size;
  for (let day = dayKey(new Date(from)); Date.parse(dayStart(day)) < to; day = shiftDay(day, 1)) {
    const midnight = Date.parse(dayStart(day));
    for (let i = 0; i < parts; i++) {
      const start = midnight + i * size;
      const end = i === parts - 1 ? Date.parse(dayEnd(day)) : start + size;
      if (start < to && end > from) spans.push({ start, end });
    }
  }
  return spans;
}

export const logVolumeQuery = (org: string, project: string, filters: LogFilters) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "logs", "volume", filters],
    staleTime: fresh.moving,
    refetchOnWindowFocus: false,
    queryFn: async ({ signal }): Promise<LogVolume | null> => {
      const filter = volumeFilter(filters);
      const params = logsParams(filters);
      const from = Date.parse(params.from);
      const to = Math.min(Date.now(), params.to ? Date.parse(params.to) : Infinity);
      if (!filter || to <= from || to - from > MAX_DAYS * DAY) return null;
      const size = bucketSize(from, to);
      const { data: rows } = data(
        await api.GET("/platform/v1/orgs/{org}/projects/{project}/usage/timeline", {
          params: {
            path: { org, project },
            // Hours of UTC would lie across two bars where the clocks are half an hour or a quarter off, and across two days.
            query: { ...filter, from: params.from, to: new Date(to).toISOString(), step: size < HOUR ? "minute" : "hour", time_zone: "instance" },
          },
          signal,
        }),
      );
      // Buckets start on the clock, as the counts do: at midnight and every four hours after it, on the hour, or on an even minute.
      // During an update the gateway of an earlier release answers, which counts the hours of UTC.
      const buckets = (size > HOUR ? zoneSpans(from, to, size) : evenSpans(from, to, size)).map((span): VolumeBucket => ({
        ...span,
        requests: 0,
        errors: 0,
      }));
      for (const r of rows) {
        const at = Date.parse(r.start);
        const b = buckets.find((x) => at < x.end);
        if (!b) continue;
        b.requests += r.requests;
        b.errors += r.errors;
      }
      return {
        buckets,
        size,
        ongoing: (buckets.at(-1)?.end ?? 0) > Date.now(),
        requests: buckets.reduce((a, b) => a + b.requests, 0),
        errors: buckets.reduce((a, b) => a + b.errors, 0),
      };
    },
  });
