import { useEffect, useState } from "react";
import type { QueryKey } from "@tanstack/react-query";

const MOMENT = 300;

/** `placeholderData` that keeps what a query showed before, but never another project's: keys begin with orgs, org, projects, project. */
export const keepInProject =
  (org: string, project: string) =>
  <T>(before: T | undefined, query: { queryKey: QueryKey } | undefined): T | undefined =>
    query?.queryKey[1] === org && query.queryKey[3] === project ? before : undefined;

/** Whether something has been waited for longer than `ms`, so a page can hold still for a quick answer without hanging on a slow one. */
export function useLate(waiting: boolean, ms: number): boolean {
  const [late, setLate] = useState(false);
  useEffect(() => {
    if (!waiting) return;
    const timer = setTimeout(() => setLate(true), ms);
    return () => {
      clearTimeout(timer);
      setLate(false);
    };
  }, [waiting, ms]);
  return waiting && late;
}

/**
 * Whether a query with `keepInProject` is to be drawn as loading. After another filter or period the rows before stay for a
 * moment, as most answers are in by then and bars in between would only flicker; a slow answer still shows its bars.
 */
export function useLoading({ isPending, isPlaceholderData }: { isPending: boolean; isPlaceholderData: boolean }): boolean {
  const late = useLate(isPlaceholderData, MOMENT);
  return isPending || late;
}
