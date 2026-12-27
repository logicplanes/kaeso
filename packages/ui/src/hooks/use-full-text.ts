import { useLayoutEffect, useRef, useState, type ReactNode, type Ref } from "react";
import { mergeRefs } from "../utils/merge-refs.js";
import { useCutOff } from "./use-cut-off.js";

const STOPS = "a[href], button, input, select, textarea, [tabindex]";

// What a line that may be cut off says in full, once it is cut, and whether the keyboard stops on it to show that, or the `hint` it has in any case. It doesn't with a
// stop inside it, nor within a button or a link, which is the stop: Tab would go through every row twice.
export function useFullText<T extends HTMLElement>(children: ReactNode, enabled: boolean, given?: Ref<T>, hint = false) {
  const own = useRef<T | null>(null);
  const [cut, watch] = useCutOff(enabled);
  const [full, setFull] = useState("");
  const [stop, setStop] = useState(true);
  useLayoutEffect(() => {
    const el = own.current;
    if (!(cut || hint) || !el) return;
    setFull(typeof children === "string" ? children : (el.textContent ?? "").trim());
    setStop(!el.querySelector(STOPS) && !el.parentElement?.closest("a[href], button"));
  }, [cut, hint, children]);
  const shown = cut && !!full;
  return { full: shown ? full : "", stop: (shown || hint) && stop, ref: mergeRefs(given, own, watch) };
}
