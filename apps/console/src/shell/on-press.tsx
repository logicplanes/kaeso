import { useEffect, useEffectEvent, useReducer, useState, useSyncExternalStore, type ComponentType, type ReactNode } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { lazyModule, type LazyModule } from "@logicplanes/kaeso-ui/utils";
import { sayPartIsMissing, sayPartIsThere } from "./late";
import { savesData } from "./still";

interface Closable {
  /** Left out by a part that is there only while it is open. */
  open?: boolean | undefined;
  onClose: () => void;
}

export interface Preloaded {
  /** Fetches the part's code and is done when that is; code that can't be fetched now is asked for again by the press. */
  preload: () => Promise<void>;
}

export type PressPart<P> = ((props: P) => ReactNode) &
  Preloaded & {
    /** Whether a press waits for the code, for the button that was pressed. */
    useWaiting: () => boolean;
  };

/** Safari and Firefox don't say which file failed; its loader names it beside this one, as the build puts them all in one folder. */
export const late = <M,>(load: () => Promise<M>) => lazyModule(load, { base: () => import.meta.url });

export const quietly = <M,>(module: LazyModule<M>) =>
  module.load().then(
    () => undefined,
    () => undefined,
  );

/**
 * A part of a page that is closed at first (a dialog, a sheet's content), whose code comes with the first press instead of with
 * the page. `Reach` around what opens it asks for the code earlier, once the page stands, so the press itself seldom waits.
 * While it does, `waiting` stands in its place. When the code can't be fetched, as in a tab that was open during an update, the
 * part closes and the shell says what is missing (late.tsx); the next press tries again.
 */
export function onPress<M, P extends Closable>(load: () => Promise<M>, part: (m: M) => ComponentType<P>, waiting?: () => ReactNode): PressPart<P> {
  const module = late(load);
  let presses = 0;
  let missed = false;
  const watchers = new Set<() => void>();
  const count = (change: 1 | -1) => {
    presses += change;
    for (const watch of watchers) watch();
  };

  function Part(props: P) {
    const open = props.open !== false;
    const [opened, setOpened] = useState(open);
    if (open && !opened) setOpened(true);
    const [, arrived] = useReducer((n: number) => n + 1, 0);
    const loaded = module.current();
    // As it was drawn: code that arrives before the effect runs still has to be drawn.
    const missing = open && !loaded;
    const failed = useEffectEvent(() => {
      missed = true;
      sayPartIsMissing();
      props.onClose();
    });
    // What a press before this one said no longer holds once the part stands.
    const stands = open && !missing;
    useEffect(() => {
      if (!stands || !missed) return;
      missed = false;
      sayPartIsThere();
    }, [stands]);
    useEffect(() => {
      if (!missing) return;
      let here = true;
      count(1);
      void module
        .load()
        .then(
          () => here && arrived(),
          () => here && failed(),
        )
        .finally(() => count(-1));
      return () => {
        here = false;
      };
    }, [missing]);
    if (!opened) return null;
    if (!loaded) return open ? waiting?.() : null;
    return <LoadedPart part={part(loaded)} props={props} />;
  }

  return Object.assign(Part, {
    preload: () => quietly(module),
    useWaiting: () =>
      useSyncExternalStore(
        (watch) => {
          watchers.add(watch);
          return () => watchers.delete(watch);
        },
        () => presses > 0,
      ),
  });
}

export function LoadedPart<P extends object>({ part: Part, props }: { part: ComponentType<P>; props: P }) {
  return <Part {...props} />;
}

// The parts are fetched quietly once no answer was on its way at three looks in a row: the page stands, and what follows it is
// in too. Looking costs less than React Query's own hook for it, which every page would load.
const LOOK_MS = 200;
const QUIET_LOOKS = 3;

/**
 * Fetches the code of what a press opens before that press: once the page stands and has nothing left to load, or at the latest
 * when a pointer, a finger or the focus is on what gets these props. Someone whose device saves data, or whose line is slow, gets it only then.
 */
export function useReach(opens: readonly Preloaded[]) {
  const reach = () => {
    for (const part of opens) void part.preload();
  };
  const reachQuietly = useEffectEvent(reach);
  const queryClient = useQueryClient();
  // A page whose button opens something else on another tab fetches that quietly, too.
  const [first] = opens;
  useEffect(() => {
    if (!first || savesData()) return;
    let quiet = 0;
    const timer = setInterval(() => {
      quiet = queryClient.isFetching() ? 0 : quiet + 1;
      if (quiet < QUIET_LOOKS) return;
      clearInterval(timer);
      reachQuietly();
    }, LOOK_MS);
    return () => clearInterval(timer);
  }, [queryClient, first]);
  return { onPointerOver: reach, onTouchStart: reach, onFocus: reach };
}

/** For a settings page's list in a `Reach`, where it is always the first child: without the room a list has as a page's first. */
export const INSIDE_REACH = "first:mt-0";

/** `useReach` for whatever is in here, such as a list whose rows open. */
export function Reach({ opens, children }: { opens: readonly Preloaded[]; children: ReactNode }) {
  return (
    <div className="contents" {...useReach(opens)}>
      {children}
    </div>
  );
}
