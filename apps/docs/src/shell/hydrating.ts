import { useSyncExternalStore } from "react";

const noSubscription = () => () => undefined;

// A part whose code loads later renders its placeholder at build time and while hydrating, so both see the same markup.
export const useHydrating = (): boolean =>
  useSyncExternalStore(
    noSubscription,
    () => false,
    () => true,
  );
