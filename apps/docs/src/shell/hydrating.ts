import { useSyncExternalStore } from "react";

const noSubscription = () => () => undefined;

// True while the build renders a page and while the browser hydrates it, false from the next render on.
export const useHydrating = (): boolean =>
  useSyncExternalStore(
    noSubscription,
    () => false,
    () => true,
  );
