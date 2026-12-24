import { useCallback, useMemo, useRef, useState } from "react";
import { useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { Skeleton } from "@logicplanes/kaeso-ui";
import type { ByIdQuery, Found } from "~/api/queries/by-id";

/** `undefined` while the answer is on its way, `null` for what isn't there or couldn't be asked for. */
export type Find<T> = (id: string) => T | null | undefined;

const answersOf = <T,>(results: { data?: Found<T> | undefined; isError: boolean }[]): (T | null | undefined)[] =>
  results.map((r) => (r.data ? r.data.item : r.isError ? null : undefined));

/** Finds things by id as a page draws them, so a page asks for what it shows, not for whole lists. */
export function useById<T>(query: (id: string) => ByIdQuery<T>, enabled: boolean): { find: Find<T>; load: (ids: readonly string[]) => Promise<Find<T>> } {
  const queryClient = useQueryClient();
  const seen = useRef(new Set<string>());
  const [asked, setAsked] = useState<string[]>([]);
  // Names are drawn while a page renders, rows of a long list even later: the lookup starts once that render is done.
  const ask = useCallback((id: string) => {
    if (seen.current.has(id)) return;
    seen.current.add(id);
    queueMicrotask(() => setAsked([...seen.current]));
  }, []);
  const answers = useQueries({ queries: asked.map((id) => ({ ...query(id), enabled })), combine: answersOf<T> });
  const known = useMemo(() => new Map(asked.map((id, i) => [id, answers[i]])), [asked, answers]);
  const find = useCallback(
    (id: string) => {
      if (!enabled) return null;
      ask(id);
      return known.get(id);
    },
    [enabled, ask, known],
  );
  const load = async (ids: readonly string[]): Promise<Find<T>> => {
    if (!enabled) return () => null;
    const found = await Promise.allSettled([...new Set(ids)].map((id) => queryClient.ensureQueryData(query(id))));
    const items = new Map(found.flatMap((f) => (f.status === "fulfilled" ? [[f.value.id, f.value.item] as const] : [])));
    return (id) => items.get(id) ?? null;
  };
  return { find, load };
}

/** A list another part of the page has loaded, or is loading, without asking for it: it names what it holds at no cost. */
export function useLoadedList<T>({ queryKey }: { queryKey: readonly unknown[] }, idOf: (item: T) => string): Find<T> {
  const { data, isFetching } = useQuery<T[]>({ queryKey, enabled: false });
  return useCallback(
    (id: string) => {
      if (!data) return isFetching ? undefined : null;
      return data.find((item) => idOf(item) === id) ?? null;
    },
    [data, isFetching, idOf],
  );
}

/** Stands where a name will be. */
export const NameOnItsWay = () => <Skeleton shape="line" className="w-full max-w-96" />;
