import { cloneElement, isValidElement, useLayoutEffect, useState, type ReactElement, type ReactNode, type RefObject } from "react";
import { observeResize } from "../../utils/observe-resize.js";
import type { PillButtonProps } from "../button/button.js";

// Two lines of 32px controls are taller than this, one never is.
const ONE_LINE = 44;

interface Fit {
  width: number;
  /** What the bar was too narrow for with the whole action: its controls' line, or its tabs, which then scroll. */
  crowded: "line" | "tabs" | null;
  short: boolean;
}

function crowding(el: HTMLElement): Fit["crowded"] {
  const tabs = el.querySelector("[role=tablist]");
  if (tabs && tabs.scrollWidth > tabs.clientWidth + 1) return "tabs";
  return el.offsetHeight > ONE_LINE ? "line" : null;
}

/** The same button as its icon alone, where it has one and a plain name. */
function shortened(action: ReactNode): ReactNode {
  if (!isValidElement<Pick<PillButtonProps, "leadingIcon" | "children">>(action)) return null;
  const { leadingIcon, children } = action.props;
  if (!leadingIcon || typeof children !== "string") return null;
  return cloneElement(action as ReactElement<Record<string, unknown>>, {
    icon: leadingIcon,
    "aria-label": children,
    leadingIcon: undefined,
    children: undefined,
  });
}

/**
 * The action as it fits beside what else stands in the bar (`beside`, whose parent is the bar). The controls shrink first,
 * then they take a second line beside the whole action. In a narrow window it keeps its icon alone, with its name as its
 * tooltip, where that keeps the controls on one line or the tabs uncut.
 */
export function useFittingAction(
  action: ReactNode,
  narrow: boolean,
  beside: RefObject<HTMLElement | null>,
  { tabs, children, end }: { tabs: ReactNode; children: ReactNode; end: ReactNode },
): ReactNode {
  const [fit, setFit] = useState<Fit>({ width: 0, crowded: null, short: false });
  const short = shortened(action);
  const shortens = narrow && short !== null;
  useLayoutEffect(() => {
    const crowded = shortens && beside.current && crowding(beside.current);
    if (!crowded) return;
    if (!fit.crowded) setFit({ ...fit, crowded, short: true });
    else if (fit.short && fit.crowded === "line") setFit({ ...fit, short: false });
  }, [shortens, fit, beside, tabs, children, end]);
  const acts = !!action;
  useLayoutEffect(() => {
    const bar = beside.current?.parentElement;
    if (!acts || !bar) return;
    return observeResize([bar], () => setFit((f) => (f.width === bar.offsetWidth ? f : { width: bar.offsetWidth, crowded: null, short: false })));
  }, [acts, beside]);
  return shortens && fit.short ? short : action;
}
