import {
  cloneElement,
  forwardRef,
  isValidElement,
  useLayoutEffect,
  useRef,
  useState,
  type HTMLAttributes,
  type KeyboardEvent,
  type ReactElement,
  type ReactNode,
} from "react";
import { useCompact } from "../../hooks/use-compact.js";
import { cn } from "../../utils/cn.js";
import { useGutterPadded, useInset } from "../../utils/inset.js";
import { observeResize } from "../../utils/observe-resize.js";
import { arrowFocus } from "../../utils/arrow-focus.js";
import { useUiText } from "../../i18n/context.js";
import type { PillButtonProps } from "../button/button.js";

export const KAESO_FILTER_ROW_VARIANTS = {
  size: {
    md: {
      classes: "px-gutter py-8",
      description: "Under a page header on an edge-to-edge page: the gutter at its sides, 48px tall on one line like a toolbar",
    },
    inset: {
      classes: "pt-16 pb-16",
      description: "In a settings column: 32px under the title (with the column's 16px), 16px above the list or table (chosen automatically)",
    },
  },
} as const;
export const KAESO_FILTER_ROW_DEFAULT_VARIANTS = { size: "md" } as const;

// Two lines of 32px controls are taller than this, one never is.
const ONE_LINE = 44;

const LINE = "flex min-w-0 flex-wrap items-center justify-between gap-x-16 gap-y-12";

interface Fit {
  width: number;
  /** What the row was too narrow for with the whole action: its filters' line, or its tabs, which then scroll. */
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

export interface FilterRowProps extends Omit<HTMLAttributes<HTMLDivElement>, "children"> {
  tabs?: ReactNode | undefined;
  children?: ReactNode | undefined;
  filtersLabel?: string | undefined;
  /** What adds to the list below, at the right end of the row; the filters give way to it, never the other way round. */
  action?: ReactNode | undefined;
  size?: keyof typeof KAESO_FILTER_ROW_VARIANTS.size | undefined;
}

export const FilterRow = forwardRef<HTMLDivElement, FilterRowProps>(function FilterRow(
  { tabs, children, filtersLabel, action, size: sizeProp, className, ...props },
  ref,
) {
  const inset = useInset();
  const phone = useCompact();
  // On a phone a settings page's lists and their controls run to its edges, so its own padding is theirs.
  const padded = useGutterPadded() && phone;
  const t = useUiText();
  const size = sizeProp ?? (inset || padded ? "inset" : "md");
  const left = useRef<HTMLDivElement>(null);
  const [fit, setFit] = useState<Fit>({ width: 0, crowded: null, short: false });
  const short = shortened(action);
  const shortens = phone && short !== null;
  // The fields shrink first, then they take a second line beside the whole action. In a window narrower than 640px the
  // action keeps its icon alone, with its name as its tooltip, where that keeps the filters on one line or the tabs uncut.
  useLayoutEffect(() => {
    const crowded = shortens && left.current && crowding(left.current);
    if (!crowded) return;
    if (!fit.crowded) setFit({ ...fit, crowded, short: true });
    else if (fit.short && fit.crowded === "line") setFit({ ...fit, short: false });
  }, [shortens, fit, tabs, children]);
  const acts = !!action;
  useLayoutEffect(() => {
    const line = left.current?.parentElement;
    if (!acts || !line) return;
    return observeResize([line], () => setFit((f) => (f.width === line.offsetWidth ? f : { width: line.offsetWidth, crowded: null, short: false })));
  }, [acts]);
  return (
    <div
      ref={ref}
      className={cn(acts ? "flex min-w-0 shrink-0 items-start gap-8" : `shrink-0 ${LINE}`, KAESO_FILTER_ROW_VARIANTS.size[size].classes, className)}
      {...props}
    >
      {/* Always there, so an action that comes or goes doesn't draw the filters anew and lose what is typed in them. */}
      <div ref={left} className={acts ? `flex-1 ${LINE}` : "contents"}>
        {tabs && <div className="flex max-w-full min-w-0">{tabs}</div>}
        {children && (
          <div
            role="toolbar"
            aria-label={filtersLabel ?? t("filterRow.filters", "Filters")}
            aria-orientation="horizontal"
            className="rings-quiet phone-controls-soft flex max-w-full min-w-0 flex-wrap items-center gap-8 max-sm:w-full"
            onKeyDown={(e: KeyboardEvent<HTMLDivElement>) => arrowFocus(e, { byItem: true })}
          >
            {children}
          </div>
        )}
      </div>
      {action && <div className="shrink-0">{shortens && fit.short ? short : action}</div>}
    </div>
  );
});
FilterRow.displayName = "FilterRow";
