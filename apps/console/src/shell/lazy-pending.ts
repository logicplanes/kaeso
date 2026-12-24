import { createElement, lazy, type ReactNode } from "react";
import { CatchBoundary } from "@tanstack/react-router";

type PendingView = () => ReactNode;

/**
 * A frame shown while a page loads, whose own code comes on demand. It keeps to itself: the router's outermost frame stands
 * outside its error boundary, so one that fails or can't be loaded would take the whole console down with the page behind it.
 */
export function lazyPending(load: () => Promise<PendingView>): PendingView & { preload: () => Promise<void> } {
  const module = () => load().then((component) => ({ default: component }));
  const View = lazy(module);
  const Pending = () =>
    createElement(CatchBoundary, {
      getResetKey: () => "",
      errorComponent: () => null,
      children: createElement(View),
    });
  return Object.assign(Pending, { preload: () => module().then(() => undefined) });
}
