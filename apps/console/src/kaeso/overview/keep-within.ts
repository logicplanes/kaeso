import type { QueryKey } from "@tanstack/react-query";
import type { GroupBy } from "~/api/queries/usage";
import type { UsageRow } from "~/api/generated/types";

/** Keeps the last period's rows on screen while the next period loads, but only for the same scope and grouping, so another project's numbers never show through. */
export function keepWithin(key: QueryKey, by: GroupBy) {
  const scope = JSON.stringify(key.slice(0, -1));
  return (previous: UsageRow[] | undefined, query: { queryKey: QueryKey } | undefined): UsageRow[] | undefined => {
    if (!query) return undefined;
    const last = query.queryKey.at(-1) as { groupBy?: string } | undefined;
    return JSON.stringify(query.queryKey.slice(0, -1)) === scope && last?.groupBy === by ? previous : undefined;
  };
}
