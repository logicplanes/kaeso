import { useCallback, useState, useSyncExternalStore } from "react";
import { useQueryClient, type Query } from "@tanstack/react-query";
import { Switch, type SwitchProps } from "@logicplanes/kaeso-ui";

const stale = { type: "active", predicate: (query: Query) => query.state.isInvalidated } as const;

/** Whether what the page shows is still from before a change. */
function useStale(watching: boolean): boolean {
  const cache = useQueryClient().getQueryCache();
  return useSyncExternalStore(
    useCallback((changed) => (watching ? cache.subscribe(changed) : () => {}), [cache, watching]),
    () => watching && cache.findAll(stale).length > 0,
  );
}

/**
 * A switch that saves when it is pressed. Its thumb goes along at once, its track says on or off only once the server has
 * answered, and it goes back when the change is refused. `save` returns what `mutateAsync` does, or `undefined` when it asks first.
 */
export function SavedSwitch({
  checked,
  save,
  ...props
}: Omit<SwitchProps, "checked" | "defaultChecked" | "onCheckedChange" | "loading" | "saving"> & {
  checked: boolean;
  save: (on: boolean) => Promise<unknown> | undefined;
}) {
  const [asked, setAsked] = useState<{ on: boolean; saved: boolean } | null>(null);
  // The answer usually is the page's new data; where it isn't, the switch keeps what was saved until that data is read again.
  const behind = useStale(!!asked?.saved);
  if (asked?.saved && (asked.on === checked || !behind)) setAsked(null);
  const press = (on: boolean) => {
    const saving = save(on);
    if (!saving) return;
    setAsked({ on, saved: false });
    saving.then(
      () => setAsked({ on, saved: true }),
      () => setAsked(null),
    );
  };
  return <Switch {...props} checked={asked?.saved ? asked.on : checked} saving={asked && !asked.saved ? asked.on : undefined} onCheckedChange={press} />;
}
