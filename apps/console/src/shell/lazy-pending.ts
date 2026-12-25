import { createElement, lazy, type ReactNode } from "react";
import { CatchBoundary } from "@tanstack/react-router";

type PendingView = () => ReactNode;

/**
 * A frame shown while a page loads, whose own code comes on demand. It keeps to itself: the router's outermost frame stands
 * outside its error boundary, so one that fails or can't be loaded would take the whole console down with the page behind it.
 * Once its code is in it draws at once: React's lazy() waits a moment even then, which would leave the page's place empty.
 */
export function lazyPending(load: () => Promise<PendingView>): PendingView & { preload: () => Promise<void> } {
  let loaded: PendingView | undefined;
  const module = () => load().then((component) => ({ default: (loaded = component) }));
  const View = lazy(module);
  const Pending = () =>
    createElement(CatchBoundary, {
      getResetKey: () => "",
      errorComponent: () => null,
      children: createElement(loaded ?? View),
    });
  return Object.assign(Pending, { preload: () => module().then(() => undefined) });
}
