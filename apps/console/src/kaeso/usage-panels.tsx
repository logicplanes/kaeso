import type { UsageRow } from "~/api/generated/types";
import { bucketsBetween, type Granularity } from "~/format/buckets";

export function byBucket(rows: UsageRow[], from: string, to: string, g: Granularity = "day") {
  const map = new Map(rows.map((r) => [r.key, r]));
  return bucketsBetween(from, to, g).map((day) => ({ day, row: map.get(day) }));
}
