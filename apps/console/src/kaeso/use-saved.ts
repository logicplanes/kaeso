import { useCallback, useState, useSyncExternalStore } from "react";
import { notifyManager, useQueryClient, type Query } from "@tanstack/react-query";

const stale = { type: "active", predicate: (query: Query) => query.state.isInvalidated } as const;

/** Whether what the page shows is still from before a change. */
function useStale(watching: boolean): boolean {
  const cache = useQueryClient().getQueryCache();
  return useSyncExternalStore(
    // The cache speaks at once, also while another component is being drawn; React Query's own hooks wait for the end of that, too.
    useCallback((changed) => (watching ? cache.subscribe(notifyManager.batchCalls(changed)) : () => {}), [cache, watching]),
    () => watching && cache.findAll(stale).length > 0,
  );
}

/**
 * What a setting that saves itself was just set to, until the page's own data says it too; nothing again when the change is
 * refused. `save` returns what `mutateAsync` does, or `undefined` when it asks first.
 */
export function useSaved<T>(current: T, save: (next: T) => Promise<unknown> | undefined) {
  const [asked, setAsked] = useState<{ value: T; saved: boolean } | null>(null);
  // The answer usually is the page's new data; where it isn't, the control keeps what was saved until that data is read again.
  const behind = useStale(!!asked?.saved);
  if (asked?.saved && (asked.value === current || !behind)) setAsked(null);
  const choose = (value: T) => {
    const saving = save(value);
    if (!saving) return;
    setAsked({ value, saved: false });
    saving.then(
      () => setAsked({ value, saved: true }),
      () => setAsked(null),
    );
  };
  return { asked, choose };
}
