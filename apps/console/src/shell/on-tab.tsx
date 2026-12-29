import { useEffect, useReducer, useState, type ComponentType, type ReactNode } from "react";
import { List } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { Missing } from "./missing";
import { LoadedPart, late, quietly, type Preloaded } from "./on-press";

/**
 * A page's tab or other half that isn't shown at first, whose code comes when it is chosen. A list's bars stand there
 * meanwhile; when the code can't be fetched, its place says so and offers another try.
 */
export function onTab<M, P extends object>(load: () => Promise<M>, part: (m: M) => ComponentType<P>): ((props: P) => ReactNode) & Preloaded {
  const module = late(load);
  function Tab(props: P) {
    const [failed, setFailed] = useState(false);
    const [, arrived] = useReducer((n: number) => n + 1, 0);
    const loaded = module.current();
    const missing = !loaded;
    useEffect(() => {
      if (!missing || failed) return;
      let here = true;
      void module.load().then(
        () => here && arrived(),
        () => here && setFailed(true),
      );
      return () => {
        here = false;
      };
    }, [missing, failed]);
    if (loaded) return <LoadedPart part={part(loaded)} props={props} />;
    return failed ? <Missing again={() => setFailed(false)} /> : <List aria-label={t("shell.loading", "Loading")} items={[]} loading />;
  }
  return Object.assign(Tab, { preload: () => quietly(module) });
}
