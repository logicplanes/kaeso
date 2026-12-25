import { useCallback, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useQueries, useQueryClient } from "@tanstack/react-query";
import { Skeleton } from "@logicplanes/kaeso-ui";
import type { ByIdQuery, Found } from "~/api/queries/by-id";

/** `undefined` while the answer is on its way, `null` for what isn't there or couldn't be asked for. */
export type Find<T> = (id: string) => T | null | undefined;

interface Answer<T> {
  item: T | null | undefined;
  failed: boolean;
}

export interface ById<T> {
  find: Find<T>;
  /** Whether it couldn't be asked for, which isn't the same as not being there. */
  failed: (id: string) => boolean;
  load: (ids: readonly string[]) => Promise<Find<T>>;
}

const answersOf = <T,>(results: { data?: Found<T> | undefined; isError: boolean }[]): Answer<T>[] =>
  results.map((r) => (r.data ? { item: r.data.item, failed: false } : { item: r.isError ? null : undefined, failed: r.isError }));

/** Finds things by id as a page draws them, so a page asks for what it shows, not for whole lists. `query` stays the same between renders. */
export function useById<T>(query: (id: string) => ByIdQuery<T>, enabled: boolean): ById<T> {
  const queryClient = useQueryClient();
  const seen = useRef(new Set<string>());
  const [asked, setAsked] = useState<string[]>([]);
  // Names are drawn while a page renders, rows of a long list even later: the lookup starts once that render is done. React
  // may put a page's first render aside, and what it sets meanwhile is lost, so those names wait until the page is there.
  const there = useRef(false);
  useLayoutEffect(() => {
    there.current = true;
    if (seen.current.size) setAsked([...seen.current]);
    return () => {
      there.current = false;
    };
  }, []);
  const ask = useCallback((id: string) => {
    if (seen.current.has(id)) return;
    seen.current.add(id);
    if (there.current) queueMicrotask(() => setAsked([...seen.current]));
  }, []);
  const answers = useQueries({ queries: asked.map((id) => ({ ...query(id), enabled })), combine: answersOf<T> });
  const known = useMemo(() => new Map(asked.map((id, i) => [id, answers[i]])), [asked, answers]);
  const find = useCallback(
    (id: string) => {
      if (!enabled) return null;
      ask(id);
      const answer = known.get(id);
      // Before the lookup starts, a name an earlier page found is there from the first frame.
      return answer ? answer.item : queryClient.getQueryData<Found<T>>(query(id).queryKey)?.item;
    },
    [enabled, ask, known, query, queryClient],
  );
  const failed = useCallback((id: string) => known.get(id)?.failed ?? false, [known]);
  const load = async (ids: readonly string[]): Promise<Find<T>> => {
    if (!enabled) return () => null;
    const found = await Promise.allSettled([...new Set(ids)].map((id) => queryClient.ensureQueryData(query(id))));
    const items = new Map(found.flatMap((f) => (f.status === "fulfilled" ? [[f.value.id, f.value.item] as const] : [])));
    return (id) => items.get(id) ?? null;
  };
  return { find, failed, load };
}

export const NameOnItsWay = () => <Skeleton shape="line" announce className="w-full max-w-96" />;
