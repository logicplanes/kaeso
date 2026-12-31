import { createElement, type ReactNode } from "react";
import { Contained } from "./late";
import { lazyReady } from "./lazy-ready";

type PendingView<P> = (props: P) => ReactNode;

/**
 * A frame shown while a page loads, whose own code comes on demand. It keeps to itself: the router's outermost frame stands
 * outside its error boundary, so one that fails or can't be loaded would take the whole console down with the page behind it.
 */
export function lazyPending<P extends object = object>(
  load: () => Promise<PendingView<P>>,
): PendingView<P> & { preload: () => Promise<void>; load: () => Promise<unknown> } {
  const View = lazyReady<P>(load);
  const Pending = (props: P) => createElement(Contained, { quiet: true, children: createElement(View, props) });
  return Object.assign(Pending, { preload: View.preload, load: View.load });
}
