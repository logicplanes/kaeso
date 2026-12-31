import { lazy, type ComponentType, type LazyExoticComponent } from "react";
import { partLost, sayPartIsThere } from "./late";
import { fetched } from "./route-file";

// Long enough for a failure to be drawn: a part that is new again before that would be fetched without end.
const DRAWN_WITHIN = 1_000;

type ReadyComponent<P> = ComponentType<P> & { preload: () => Promise<void>; load: () => Promise<unknown> };

/**
 * A part split from its page that draws in the page's own frame once `preload` has brought its code. A plain `lazy` part
 * suspends on its first render even when its code is in, and React reveals it a frame or more later, often hundreds of
 * milliseconds, moving whatever sits below it. It also keeps a failure for good; this one is asked for again once whoever
 * keeps its failure (`Late`, the page's own error) draws it anew.
 */
export function lazyReady<P extends object>(load: () => Promise<ComponentType<P>>): ReadyComponent<P> {
  let loaded: ComponentType<P> | undefined;
  let loading: Promise<ComponentType<P>> | undefined;
  const get = () =>
    (loading ??= fetched(load).then(
      (component) => {
        if (part.said) sayPartIsThere();
        part.said = false;
        return (loaded = component);
      },
      (error: unknown) => {
        loading = undefined;
        throw error;
      },
    ));
  // Whoever asks while an older try is still failing, as after a lost connection came back, has a try of their own after it.
  const own = () => (loading ? get().catch(get) : get());
  let Lazy: LazyExoticComponent<ComponentType<P>>;
  const renew = () => {
    Lazy = lazy(() =>
      own().then(
        (component) => ({ default: component }),
        (error: Error) => {
          partLost(error, part);
          // Someone who leaves its page meanwhile never sees the failure, and would find it there again when they come back.
          setTimeout(renew, DRAWN_WITHIN);
          throw error;
        },
      ),
    );
  };
  const part = { renew, said: false };
  renew();
  function Ready(props: P) {
    const Component = (loaded ?? Lazy) as ComponentType<P>;
    return <Component {...props} />;
  }
  // Quiet, as `onPress` is: whoever leaves while it loads, or never opens the part, misses nothing, and the part itself says it is missing.
  const done = () => undefined;
  return Object.assign(Ready, { preload: () => get().then(done, done), load: get });
}
