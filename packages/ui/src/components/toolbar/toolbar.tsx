import { forwardRef, useEffect, useRef, type HTMLAttributes, type InputHTMLAttributes, type KeyboardEvent, type ReactNode } from "react";
import { useCompact } from "../../hooks/use-compact.js";
import { useUiText } from "../../i18n/context.js";
import { cn } from "../../utils/cn.js";
import { useGutterPadded, useInset } from "../../utils/inset.js";
import { arrowFocus, ownStop, rowItems } from "../../utils/arrow-focus.js";
import { observeResize } from "../../utils/observe-resize.js";
import { Input, type InputProps } from "../input/input.js";
import { useFittingAction } from "./action.js";

export const KAESO_TOOLBAR_VARIANTS = {
  size: {
    md: { classes: "px-gutter py-8", description: "Under a page's header: the gutter at its sides, 48px tall with one line of controls (default)" },
    inset: {
      classes: "py-16",
      description: "In a settings column, chosen there by itself: no side padding, 16px above it and above the list under it",
    },
  },
  overflow: {
    wrap: { classes: "", description: "Controls that don't fit move to a second line (default)" },
    scroll: {
      classes: "overflow-x-auto overscroll-x-contain scrollbar-none scroll-fade-x",
      description: "Deprecated: on a phone the bar stays one line and scrolls sideways, fading at the cut edge",
    },
  },
} as const;
export const KAESO_TOOLBAR_DEFAULT_VARIANTS = { size: "md", overflow: "wrap" } as const;

export interface ToolbarProps extends HTMLAttributes<HTMLDivElement> {
  "aria-label"?: string | undefined;
  tabs?: ReactNode | undefined;
  children?: ReactNode | undefined;
  end?: ReactNode | undefined;
  action?: ReactNode | undefined;
  size?: keyof typeof KAESO_TOOLBAR_VARIANTS.size | undefined;
  /** @deprecated The next minor release removes it; on a phone, put a bar's many filters behind one button. */
  overflow?: keyof typeof KAESO_TOOLBAR_VARIANTS.overflow | undefined;
}

// Every part is always there, so an action, tabs or a sort that comes or goes doesn't draw the controls anew and lose what
// is typed in them.
const Root = forwardRef<HTMLDivElement, ToolbarProps>(function Toolbar(
  { tabs, children, end, action, size: sizeProp, overflow = "wrap", "aria-label": label, className, onKeyDown, onFocus, ...props },
  ref,
) {
  const t = useUiText();
  const inset = useInset();
  const narrow = useCompact();
  // On a phone a settings page's lists and their controls run to its edges, so its own padding is theirs.
  const padded = useGutterPadded() && narrow;
  const size = sizeProp ?? (inset || padded ? "inset" : "md");
  const beside = useRef<HTMLDivElement | null>(null);
  const controls = useRef<HTMLDivElement | null>(null);
  const current = useRef<HTMLElement | null>(null);
  const fitting = useFittingAction(action, narrow, beside, { tabs, children, end });
  const holds = !!children || !!end;
  const scrolls = narrow && overflow === "scroll";
  const items = () => (controls.current ? rowItems(controls.current) : []);
  useEffect(() => {
    const bar = controls.current;
    if (!bar) return;
    const rove = () => {
      const stops = rowItems(bar).filter((el) => !ownStop(el));
      const stop = current.current && stops.includes(current.current) ? current.current : stops[0];
      for (const el of stops) {
        el.dataset.roving = "";
        el.tabIndex = el === stop ? 0 : -1;
      }
    };
    rove();
    const watch = new MutationObserver(rove);
    watch.observe(bar, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled", "hidden"] });
    return () => watch.disconnect();
  }, [holds]);
  useEffect(() => {
    const line = beside.current;
    const root = line?.parentElement;
    if (!scrolls || !root) return;
    const fade = () => {
      const start = Math.abs(root.scrollLeft);
      const rest = root.scrollWidth - root.clientWidth - start;
      root.style.setProperty("--scroll-area-overflow-x-start", `${Math.max(0, start)}px`);
      root.style.setProperty("--scroll-area-overflow-x-end", `${Math.max(0, rest)}px`);
    };
    fade();
    root.addEventListener("scroll", fade, { passive: true });
    const stop = observeResize([root, line], fade);
    return () => {
      root.removeEventListener("scroll", fade);
      stop();
    };
  }, [scrolls]);
  const oneLine = scrolls && "flex-none flex-nowrap";
  const last = narrow && "phone-ends-flush";
  return (
    <div
      ref={ref}
      className={cn(
        "rings-quiet phone-controls-soft flex min-w-0 shrink-0 items-start gap-8",
        KAESO_TOOLBAR_VARIANTS.size[size].classes,
        KAESO_TOOLBAR_VARIANTS.overflow[scrolls ? "scroll" : "wrap"].classes,
        className,
      )}
      onFocus={(e) => {
        onFocus?.(e);
        const target = e.target as HTMLElement;
        const stops = items().filter((el) => !ownStop(el));
        if (!stops.includes(target)) return;
        current.current = target;
        for (const el of stops) el.tabIndex = el === target ? 0 : -1;
      }}
      onKeyDown={(e: KeyboardEvent<HTMLDivElement>) => {
        onKeyDown?.(e);
        arrowFocus(e, items());
      }}
      {...props}
    >
      <div ref={beside} className={cn("flex min-w-0 flex-1 flex-wrap items-start justify-between gap-x-16 gap-y-8", oneLine)}>
        {tabs && <div className="flex max-w-full min-w-0">{tabs}</div>}
        {holds && (
          <div
            ref={controls}
            role="toolbar"
            aria-label={label ?? t("filterRow.filters", "Filters")}
            aria-orientation="horizontal"
            className={cn("flex max-w-full min-w-0 flex-wrap items-start gap-8", tabs ? "max-sm:w-full" : "flex-1", oneLine)}
          >
            <div className={cn("flex min-h-32 min-w-0 flex-1 basis-160 flex-wrap items-center gap-8", oneLine, scrolls && "*:shrink-0", !end && last)}>
              {children}
            </div>
            {end && <div className={cn("flex max-w-full shrink-0 flex-wrap items-center gap-8", last)}>{end}</div>}
          </div>
        )}
      </div>
      {action && <div className="shrink-0">{fitting}</div>}
    </div>
  );
});
Root.displayName = "Toolbar";

export interface ToolbarSearchProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "type" | "size" | "prefix">, Pick<InputProps, "shortcut" | "onClear"> {
  onValueChange?: ((value: string) => void) | undefined;
}

export const Search = forwardRef<HTMLInputElement, ToolbarSearchProps>(function ToolbarSearch({ onValueChange, onChange, onClear, className, ...props }, ref) {
  const clear = () => {
    onValueChange?.("");
    onClear?.();
  };
  return (
    <div className={cn("min-w-0 flex-1 basis-160 sm:max-w-240", className)}>
      <Input
        ref={ref}
        type="search"
        size="sm"
        onChange={(e) => {
          onChange?.(e);
          onValueChange?.(e.target.value);
        }}
        onClear={onValueChange ? clear : onClear}
        {...props}
      />
    </div>
  );
});
Search.displayName = "Toolbar.Search";

export const Spacer = forwardRef<HTMLSpanElement>(function ToolbarSpacer(_props, ref) {
  // Without the gap of its own it would push a full line's last control onto a second one.
  return <span ref={ref} aria-hidden className="-ms-8 flex-1" />;
});
Spacer.displayName = "Toolbar.Spacer";

export const Toolbar = Object.assign(Root, { Search, Spacer });
