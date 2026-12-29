import { useEffect, useReducer } from "react";
import { whenStill } from "./still";
import { firstToast, markToasterMounted, onToastWanted } from "./toast";
import { Late } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";

const LazyToaster = lazyReady(() =>
  Promise.race([whenStill(), firstToast()])
    .then(() => import("@logicplanes/kaeso-ui/toast"))
    .then(
      ({ Toaster }) =>
        function MountedToaster() {
          useEffect(markToasterMounted, []);
          return <Toaster />;
        },
    ),
);

export function AppToaster() {
  // Code that was lost is asked for again with the next notice, or none would ever show.
  const [asks, ask] = useReducer((n: number) => n + 1, 0);
  return (
    <Late quiet asked={asks} onFail={() => onToastWanted(ask)}>
      <LazyToaster />
    </Late>
  );
}
