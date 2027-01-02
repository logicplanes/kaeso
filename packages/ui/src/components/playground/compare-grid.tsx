import {
  Children,
  createContext,
  forwardRef,
  isValidElement,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactElement,
  type ReactNode,
} from "react";
import { cn } from "@logicplanes/taso/utils";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "@logicplanes/taso/button";
import { useUiText } from "@logicplanes/taso/i18n";

export const KAESO_COMPARE_GRID_VARIANTS = {
  divider: {
    hairline: { classes: "hairline-l", description: "Columns separated by a hairline, edge to edge (default)" },
    none: { classes: "", description: "No line between columns: columns that sit in panels of their own" },
  },
} as const;
export const KAESO_COMPARE_GRID_DEFAULT_VARIANTS = { divider: "hairline" } as const;

interface GridContext {
  index: number;
  count: number;
  divider: keyof typeof KAESO_COMPARE_GRID_VARIANTS.divider;
  add: ReactNode;
  removing: (index: number) => void;
}
const ColumnContext = createContext<GridContext>({ index: 0, count: 1, divider: "hairline", add: null, removing: () => {} });

const FOCUSABLE = "button:not([disabled]), [href], input:not([disabled]), select, textarea, [tabindex]:not([tabindex='-1'])";

function focusIn(column: Element | undefined, preferred?: string) {
  const header = column?.querySelector("header");
  const el = (preferred ? header?.querySelector<HTMLElement>(preferred) : null) ?? header?.querySelector<HTMLElement>(FOCUSABLE);
  el?.focus({ preventScroll: true });
}

export interface CompareGridProps {
  children: ReactNode;
  "aria-label": string;
  onAdd?: (() => void) | undefined;
  addLabel?: string | undefined;
  max?: number | undefined;
  active?: number | undefined;
  onActiveChange?: ((index: number) => void) | undefined;
  divider?: keyof typeof KAESO_COMPARE_GRID_VARIANTS.divider | undefined;
  className?: string | undefined;
}

const Root = forwardRef<HTMLDivElement, CompareGridProps>(function CompareGrid(
  { children, "aria-label": ariaLabel, onAdd, addLabel, max = 4, active, onActiveChange, divider = "hairline", className },
  ref,
) {
  const t = useUiText();
  const columns = Children.toArray(children).filter(isValidElement) as ReactElement<CompareColumnProps>[];
  const count = columns.length;
  const scroller = useRef<HTMLDivElement | null>(null);
  const [current, setCurrent] = useState(0);
  const shown = Math.min(active ?? current, Math.max(0, count - 1));
  const target = useRef<number | null>(null);
  const changed = useRef(onActiveChange);
  useLayoutEffect(() => {
    changed.current = onActiveChange;
  });

  const scrollTo = useCallback((i: number) => {
    const el = scroller.current?.children[i] as HTMLElement | undefined;
    const box = scroller.current;
    if (!el || !box) return;
    target.current = box.scrollLeft === el.offsetLeft ? null : i;
    const reduce = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
    box.scrollTo({ left: el.offsetLeft, behavior: reduce ? "auto" : "smooth" });
  }, []);
  const go = (i: number) => {
    const next = Math.max(0, Math.min(count - 1, i));
    setCurrent(next);
    onActiveChange?.(next);
    scrollTo(next);
  };
  useEffect(() => {
    if (active !== undefined) scrollTo(active);
  }, [active, scrollTo]);
  const before = useRef(count);
  const adding = useRef(false);
  const removed = useRef<number | null>(null);
  useLayoutEffect(() => {
    const columnsNow = scroller.current?.children;
    if (count > before.current) {
      setCurrent(count - 1);
      changed.current?.(count - 1);
      scrollTo(count - 1);
      if (adding.current) focusIn(columnsNow?.[count - 1]);
    } else if (count < before.current && removed.current !== null) {
      const at = Math.min(removed.current, count - 1);
      focusIn(columnsNow?.[at], "[data-compare-remove]");
    }
    adding.current = false;
    removed.current = null;
    before.current = count;
  }, [count, scrollTo]);
  const removing = useCallback((index: number) => {
    removed.current = index;
  }, []);

  const [edges, setEdges] = useState<{ overflow: boolean; start: boolean; end: boolean } | null>(null);
  const fade = useCallback(() => {
    const box = scroller.current;
    if (!box) return;
    const end = box.scrollWidth - box.clientWidth - box.scrollLeft;
    box.style.setProperty("--k-fade-start", box.scrollLeft > 1 ? "24px" : "0px");
    box.style.setProperty("--k-fade-end", end > 1 ? "24px" : "0px");
    const next = { overflow: box.scrollWidth - box.clientWidth > 1, start: box.scrollLeft <= 1, end: end <= 1 };
    setEdges((e) => (e && e.overflow === next.overflow && e.start === next.start && e.end === next.end ? e : next));
  }, []);
  useLayoutEffect(() => {
    const box = scroller.current;
    if (!box || typeof ResizeObserver === "undefined") return;
    fade();
    const ro = new ResizeObserver(fade);
    ro.observe(box);
    for (const column of box.children) ro.observe(column);
    return () => ro.disconnect();
  }, [fade, count]);

  const onScroll = () => {
    fade();
    const box = scroller.current;
    const first = box?.children[0] as HTMLElement | undefined;
    if (!box || !first || !first.offsetWidth) return;
    const i = Math.max(0, Math.min(count - 1, Math.round(box.scrollLeft / first.offsetWidth)));
    if (target.current !== null) {
      if (i !== target.current) return;
      target.current = null;
    }
    if (i !== shown) {
      setCurrent(i);
      onActiveChange?.(i);
    }
  };

  const release = () => {
    target.current = null;
  };

  const full = count >= max;
  const add = onAdd ? (
    <Button
      variant="ghost"
      icon={icons.add}
      aria-label={addLabel ?? t("compareGrid.addModel", "Add model")}
      size="sm"
      onClick={() => {
        adding.current = true;
        onAdd();
      }}
      disabled={full}
      {...(full ? { disabledReason: t("compareGrid.compareUpTo", "Compare up to {max} at once", { max }) } : {})}
    />
  ) : null;
  const label = columns[shown]?.props.label ?? "";
  const switcher = edges?.overflow ? "flex" : "flex md:hidden";
  const atStart = edges?.overflow ? edges.start : shown === 0;
  const atEnd = edges?.overflow ? edges.end : shown >= count - 1;
  const position = { index: shown + 1, count };

  return (
    <div ref={ref} role="group" aria-label={ariaLabel} className={cn("flex h-full min-h-0 min-w-0 flex-col", className)}>
      {(count > 1 || edges?.overflow) && (
        <div className={cn("h-44 shrink-0 items-center gap-4 px-gutter hairline-b", switcher)}>
          <Button
            variant="ghost"
            icon={icons.chevronLeft}
            aria-label={t("compareGrid.previousColumn", "Previous column")}
            size="sm"
            disabled={atStart}
            onClick={() => go(shown - 1)}
          />
          <span aria-live="polite" className="min-w-0 flex-1 truncate text-center text-small text-fg-secondary tabular">
            <span className="sr-only">{t("compareGrid.namedPosition", "{label}, {index} of {count}", { label, ...position })}</span>
            <span aria-hidden>{t("compareGrid.position", "{index} of {count}", position)}</span>
          </span>
          <Button
            variant="ghost"
            icon={icons.chevronRight}
            aria-label={t("compareGrid.nextColumn", "Next column")}
            size="sm"
            disabled={atEnd}
            onClick={() => go(shown + 1)}
          />
          {add && <span className="contents md:hidden">{add}</span>}
        </div>
      )}
      <div className="flex min-h-0 min-w-0 flex-1">
        <div
          ref={scroller}
          onScroll={onScroll}
          onPointerDown={release}
          onWheel={release}
          onTouchStart={release}
          onKeyDown={release}
          className="relative min-h-0 min-w-0 flex-1 compare-grid"
        >
          {columns.map((col, i) => (
            <ColumnContext.Provider key={col.key ?? i} value={{ index: i, count, divider, add: i === count - 1 ? add : null, removing }}>
              {col}
            </ColumnContext.Provider>
          ))}
        </div>
      </div>
    </div>
  );
});
Root.displayName = "CompareGrid";

export interface CompareColumnProps {
  label: string;
  header: ReactNode;
  actions?: ReactNode | undefined;
  children?: ReactNode | undefined;
  footer?: ReactNode | undefined;
  onRemove?: (() => void) | undefined;
  removeLabel?: string | undefined;
  stickToEnd?: boolean | undefined;
  followKey?: string | number | undefined;
  className?: string | undefined;
}

const UP_KEYS = new Set(["ArrowUp", "PageUp", "Home"]);

function useStickToEnd(enabled: boolean, followKey: unknown) {
  const body = useRef<HTMLDivElement | null>(null);
  const content = useRef<HTMLDivElement | null>(null);
  const pinned = useRef(true);
  useEffect(() => {
    const el = body.current;
    const inner = content.current;
    if (!enabled || !el || !inner || typeof ResizeObserver === "undefined") return;
    let last = el.scrollTop;
    let touchY: number | null = null;
    const toEnd = () => el.scrollHeight - el.clientHeight - el.scrollTop;
    const fade = () => {
      el.style.setProperty("--scroll-area-overflow-y-start", `${Math.max(0, el.scrollTop)}px`);
      el.style.setProperty("--scroll-area-overflow-y-end", `${Math.max(0, toEnd())}px`);
    };
    // A trackpad scrolls up a few pixels at a time; the reader's intent lets go at once, before
    // the next frame of a stream pulls the column back down.
    const release = () => {
      if (el.scrollHeight > el.clientHeight && el.scrollTop > 0) pinned.current = false;
    };
    const onScroll = () => {
      fade();
      if (toEnd() <= 2) pinned.current = true;
      else if (el.scrollTop < last - 1) pinned.current = false;
      last = el.scrollTop;
    };
    const onWheel = (e: WheelEvent) => {
      if (e.deltaY < 0) release();
    };
    const onKey = (e: KeyboardEvent) => {
      if (UP_KEYS.has(e.key)) release();
    };
    const onTouchStart = (e: TouchEvent) => {
      touchY = e.touches[0]?.clientY ?? null;
    };
    const onTouchMove = (e: TouchEvent) => {
      const y = e.touches[0]?.clientY;
      if (y === undefined) return;
      if (touchY !== null && y > touchY) release();
      touchY = y;
    };
    const ro = new ResizeObserver(() => {
      if (pinned.current) {
        el.scrollTop = el.scrollHeight;
        last = el.scrollTop;
      }
      fade();
    });
    el.addEventListener("scroll", onScroll, { passive: true });
    el.addEventListener("wheel", onWheel, { passive: true });
    el.addEventListener("keydown", onKey);
    el.addEventListener("touchstart", onTouchStart, { passive: true });
    el.addEventListener("touchmove", onTouchMove, { passive: true });
    ro.observe(inner);
    ro.observe(el);
    return () => {
      el.removeEventListener("scroll", onScroll);
      el.removeEventListener("wheel", onWheel);
      el.removeEventListener("keydown", onKey);
      el.removeEventListener("touchstart", onTouchStart);
      el.removeEventListener("touchmove", onTouchMove);
      ro.disconnect();
    };
  }, [enabled]);
  useLayoutEffect(() => {
    const el = body.current;
    if (!enabled || !el || followKey === undefined) return;
    pinned.current = true;
    el.scrollTop = el.scrollHeight;
  }, [enabled, followKey]);
  return { body, content };
}

const Column = forwardRef<HTMLElement, CompareColumnProps>(function CompareGridColumn(
  { label, header, actions, children, footer, onRemove, removeLabel, stickToEnd = true, followKey, className },
  ref,
) {
  const t = useUiText();
  const { index, count, divider, add, removing } = useContext(ColumnContext);
  const { body, content } = useStickToEnd(stickToEnd, followKey);
  return (
    <section
      ref={ref}
      aria-label={label}
      className={cn(
        "row-span-3 grid min-h-0 min-w-0 snap-start snap-always grid-rows-subgrid",
        index > 0 && KAESO_COMPARE_GRID_VARIANTS.divider[divider].classes,
        className,
      )}
    >
      <header className="flex h-52 min-w-0 items-center gap-4 px-gutter hairline-b">
        <div className="flex min-w-0 flex-1 items-center">{header}</div>
        {actions}
        {onRemove && count > 1 && (
          <Button
            variant="ghost"
            data-compare-remove=""
            icon={icons.close}
            aria-label={removeLabel ?? t("compareGrid.remove", "Remove {label}", { label })}
            size="sm"
            onClick={() => {
              removing(index);
              onRemove();
            }}
          />
        )}
        {add && <span className={cn("flex shrink-0", count > 1 && "max-md:hidden")}>{add}</span>}
      </header>
      <div className="min-h-0 min-w-0 compare-thread">
        <div
          ref={body}
          tabIndex={0}
          aria-label={t("compareGrid.thread", "{label} thread", { label })}
          role="region"
          className="relative h-full min-h-0 overflow-y-auto overscroll-contain outline-none scrollbar-quiet scroll-fade-y"
        >
          <div ref={content} className="flex min-h-full flex-col px-gutter pt-16 pb-24">
            {children}
          </div>
        </div>
      </div>
      {footer !== undefined && footer !== null && (
        <footer className="flex min-h-44 min-w-0 items-start px-gutter pt-12 pb-12">
          <div className="min-w-0 px-12">{footer}</div>
        </footer>
      )}
    </section>
  );
});
Column.displayName = "CompareGrid.Column";

/** Used inside Kaeso; no component to choose. */
export const CompareGrid = Object.assign(Root, { Column });
