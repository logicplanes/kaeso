import { forwardRef, useEffect, useMemo, useRef, type HTMLAttributes, type KeyboardEvent } from "react";
import { useCompact } from "../../hooks/use-compact.js";
import { cn } from "../../utils/cn.js";
import { useGutterPadded, useInset } from "../../utils/inset.js";
import { arrowFocus, rowItems } from "../../utils/arrow-focus.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { observeResize } from "../../utils/observe-resize.js";

export const KAESO_TOOLBAR_VARIANTS = {
  size: {
    md: {
      classes: "min-h-48 gap-8 px-gutter py-6",
      description: "48px, the gutter at its sides, under the page header (default); one tab stop, arrows move between controls",
    },
    inset: { classes: "min-h-48 gap-8 px-0 py-6", description: "48px without side padding, inside padded content" },
  },
  overflow: {
    wrap: { classes: "flex-wrap", description: "Controls that don't fit move to a second line (default)" },
    scroll: {
      classes: "flex-wrap max-sm:flex-nowrap max-sm:overflow-x-auto max-sm:overscroll-x-contain max-sm:scrollbar-none max-sm:scroll-fade-x max-sm:*:shrink-0",
      description: "On a phone the bar stays one line and scrolls sideways, fading at the cut edge; for a bar of many filters",
    },
  },
} as const;
export const KAESO_TOOLBAR_DEFAULT_VARIANTS = { size: "md", overflow: "wrap" } as const;

export interface ToolbarProps extends HTMLAttributes<HTMLDivElement> {
  size?: keyof typeof KAESO_TOOLBAR_VARIANTS.size | undefined;
  overflow?: keyof typeof KAESO_TOOLBAR_VARIANTS.overflow | undefined;
  "aria-label": string;
}

const Root = forwardRef<HTMLDivElement, ToolbarProps>(function Toolbar({ size: sizeProp, overflow = "wrap", className, onKeyDown, onFocus, ...props }, ref) {
  const inset = useInset();
  const phone = useCompact();
  // On a phone a settings page's lists and their controls run to its edges, so its own padding is theirs.
  const padded = useGutterPadded() && phone;
  const size = sizeProp ?? (inset || padded ? "inset" : "md");
  const own = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
  const current = useRef<HTMLElement | null>(null);
  useEffect(() => {
    const bar = own.current;
    if (!bar) return;
    const rove = () => {
      const items = rowItems(bar);
      const stop = current.current && items.includes(current.current) ? current.current : items[0];
      for (const el of items) {
        el.dataset.roving = "";
        el.tabIndex = el === stop ? 0 : -1;
      }
    };
    rove();
    const fade = () => {
      if (overflow !== "scroll") return;
      const start = Math.abs(bar.scrollLeft);
      const end = bar.scrollWidth - bar.clientWidth - start;
      bar.style.setProperty("--scroll-area-overflow-x-start", `${Math.max(0, start)}px`);
      bar.style.setProperty("--scroll-area-overflow-x-end", `${Math.max(0, end)}px`);
    };
    fade();
    bar.addEventListener("scroll", fade, { passive: true });
    const sized = () => (overflow === "scroll" ? observeResize([bar, ...bar.children], fade) : () => {});
    let stop = sized();
    const watch = new MutationObserver(() => {
      rove();
      stop();
      stop = sized();
      fade();
    });
    watch.observe(bar, { childList: true, subtree: true, attributes: true, attributeFilter: ["disabled", "hidden"] });
    return () => {
      watch.disconnect();
      bar.removeEventListener("scroll", fade);
      stop();
    };
  }, [overflow]);
  return (
    <div
      ref={refs}
      role="toolbar"
      aria-orientation="horizontal"
      className={cn(
        "max-sm:phone-ends-flush rings-quiet phone-controls-soft flex shrink-0 items-center",
        KAESO_TOOLBAR_VARIANTS.size[size].classes,
        KAESO_TOOLBAR_VARIANTS.overflow[overflow].classes,
        className,
      )}
      onFocus={(e) => {
        onFocus?.(e);
        const bar = own.current;
        const target = e.target as HTMLElement;
        if (!bar || !rowItems(bar).includes(target)) return;
        current.current = target;
        for (const el of rowItems(bar)) el.tabIndex = el === target ? 0 : -1;
      }}
      onKeyDown={(e: KeyboardEvent<HTMLDivElement>) => {
        onKeyDown?.(e);
        arrowFocus(e, { items: rowItems });
      }}
      {...props}
    />
  );
});
Root.displayName = "Toolbar";

const Spacer = forwardRef<HTMLSpanElement>(function ToolbarSpacer(_props, ref) {
  return <span ref={ref} aria-hidden className="flex-1" />;
});
Spacer.displayName = "Toolbar.Spacer";

export const Toolbar = Object.assign(Root, { Spacer });
