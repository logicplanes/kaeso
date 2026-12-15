import type * as React from "react";
import {
  createContext,
  forwardRef,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactElement,
  type ReactNode,
  type Ref,
} from "react";
import { holdResizes, observeResize } from "../../utils/observe-resize.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { useStoredState } from "../../hooks/use-stored-state.js";
import { SidebarSheetContext } from "./sidebar-context.js";
import { NavWordmark } from "../logo/nav-wordmark.js";
import { lazyModule, useLazyModule } from "../../utils/lazy-module.js";
import { whenIdle } from "../../utils/when-idle.js";
import { HandedTrigger, triggerPropsStore } from "../tooltip/trigger-props.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useUiText } from "../../i18n/context.js";

const strong = (text: string) =>
  text.split("**").map((part, i) =>
    i % 2 ? (
      <span key={i} className="font-semibold text-fg">
        {part}
      </span>
    ) : (
      part
    ),
  );

export interface SidebarToggleOptions {
  /** Slide the sidebar and the page instead of switching at once; leave it off for keyboard toggles, which never animate. Default `true`. */
  animate?: boolean | undefined;
}

interface SidebarCtx {
  rail: boolean;
  setRail: (v: boolean) => void;
  /** Whether the sidebar shown is the app's, with a rail that stays when its panel hides (`AppSidebar`). */
  railed: boolean;
  setRailed: (v: boolean) => void;
  collapsed: boolean;
  setCollapsed: (v: boolean, options?: SidebarToggleOptions) => void;
  peeking: boolean;
  setPeeking: (v: boolean) => void;
  width: number;
  setWidth: (v: number) => void;
  storageKey: string | undefined;
  shortcut: boolean;
}
const Ctx = createContext<SidebarCtx>({
  rail: false,
  setRail: () => undefined,
  railed: false,
  setRailed: () => undefined,
  collapsed: false,
  setCollapsed: () => undefined,
  peeking: false,
  setPeeking: () => undefined,
  width: 248,
  setWidth: () => undefined,
  storageKey: undefined,
  shortcut: false,
});
export const useSidebar = () => useContext(Ctx);

// Items, groups and the brand only need these two; reading them apart from the rest keeps a collapse,
// a drag or a peek from rendering every row of the sidebar again.
const LayoutCtx = createContext<{ rail: boolean; storageKey: string | undefined }>({ rail: false, storageKey: undefined });
/** What the documentation sidebar's rows read: whether it is a rail, and where folds are remembered. */
export const useSidebarLayout = () => useContext(LayoutCtx);
const SlideCtx = createContext<{ current: boolean }>({ current: false });
/** Whether the next collapse or expand slides; the app's sidebar reads it beside this one. */
export const SidebarSlideContext = SlideCtx;

export interface SidebarProviderProps {
  children: ReactNode;
  storageKey?: string | undefined;
  defaultRail?: boolean | undefined;
  shortcut?: boolean | undefined;
}

export function Provider({ children, storageKey, defaultRail = false, shortcut = true }: SidebarProviderProps) {
  const [rail, setRail] = useStoredState(storageKey ? `${storageKey}:rail` : undefined, defaultRail);
  const [railed, setRailed] = useState(false);
  const [storedWidth, setWidth] = useStoredState(storageKey ? `${storageKey}:width` : undefined, 248);
  const width = clampWidth(storedWidth);
  const [collapsed, setCollapsedState] = useStoredState(storageKey ? `${storageKey}:collapsed` : undefined, false);
  const [peeking, setPeeking] = useState(false);
  const lastFocus = useRef<HTMLElement | null>(null);
  const slide = useRef(false);
  const setCollapsed = useCallback(
    (v: boolean, options?: SidebarToggleOptions) => {
      const active = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      const leaving = v && !!active?.closest("[data-sidebar-root]");
      const returning = !v && !!active?.closest("[data-sidebar-expand]");
      if (leaving) lastFocus.current = active;
      slide.current = options?.animate ?? true;
      setCollapsedState(v);
      setPeeking(false);
      // Beside a rail its current area's square brings the panel back; without one the page's expand button does.
      const back = railed ? "[data-sidebar-rail] [data-sidebar-collapse]" : "[data-sidebar-expand]";
      if (leaving) requestAnimationFrame(() => document.querySelector<HTMLElement>(back)?.focus());
      if (returning)
        requestAnimationFrame(() => {
          const back = lastFocus.current?.isConnected ? lastFocus.current : null;
          (back ?? document.querySelector<HTMLElement>("[data-sidebar-root] [data-sidebar-collapse]"))?.focus();
        });
    },
    [setCollapsedState, railed],
  );
  useEffect(() => {
    if (!shortcut) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "[" || e.defaultPrevented || e.repeat || e.metaKey || (e.ctrlKey && !e.altKey)) return;
      const t = e.target;
      if (t instanceof HTMLElement && (t.isContentEditable || t.closest(TYPING))) return;
      if (document.querySelector('[aria-modal="true"]') || !window.matchMedia("(min-width: 1024px)").matches) return;
      setCollapsed(!collapsed, { animate: false });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [collapsed, setCollapsed, shortcut]);
  const value = useMemo(
    () => ({ rail, setRail, railed, setRailed, collapsed, setCollapsed, peeking, setPeeking, width, setWidth, storageKey, shortcut }),
    [rail, setRail, railed, collapsed, setCollapsed, peeking, width, setWidth, storageKey, shortcut],
  );
  const layout = useMemo(() => ({ rail, storageKey }), [rail, storageKey]);
  return (
    <Ctx.Provider value={value}>
      <LayoutCtx.Provider value={layout}>
        <SlideCtx.Provider value={slide}>{children}</SlideCtx.Provider>
      </LayoutCtx.Provider>
    </Ctx.Provider>
  );
}
Provider.displayName = "Sidebar.Provider";

const TYPING = 'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="textbox"], [role="combobox"], [role="searchbox"]';

const HINT_DELAY = 500;

export const SIDEBAR_MIN = 232;
export const SIDEBAR_MAX = 280;

const clampWidth = (v: number) => Math.round(Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, Number.isFinite(v) ? v : 248)));

export const reducedMotion = () => typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
const offsetX = (el: HTMLElement) => {
  const transform = getComputedStyle(el).transform;
  return !transform || transform === "none" || typeof DOMMatrixReadOnly === "undefined" ? 0 : new DOMMatrixReadOnly(transform).m41;
};
const ms = (v: string) => (parseFloat(v) || 0) * (/\ds\s*$/.test(v) ? 1000 : 1);

// The column changes size once and the sidebar and the page slide into place on the compositor: animating the
// column's width instead lays the whole page out again, and runs every resize observer in it, on every frame.
export function slideColumn(column: HTMLElement, panel: HTMLElement, from: number, to: number, hidden: boolean, panelWidth: number) {
  if (typeof panel.animate !== "function") return;
  const style = getComputedStyle(column);
  const timing = { duration: ms(style.getPropertyValue("--k-duration-sheet")), easing: style.getPropertyValue("--k-ease-drawer").trim() || "ease-out" };
  const frame = column.closest("[data-app-frame]");
  // A page inside another app frame (an embedded preview) already moves with the column that holds it.
  const pages = [...(frame ?? column.ownerDocument).querySelectorAll<HTMLElement>("[data-sidebar-follows]")].filter(
    (el) => el.closest("[data-app-frame]") === frame,
  );
  for (const page of pages) {
    const at = offsetX(page) + from - to;
    for (const running of page.getAnimations()) running.cancel();
    holdResizes(page.animate([{ transform: `translateX(${at}px)` }, { transform: "translateX(0)" }], timing).finished);
  }
  const running = panel.getAnimations();
  const at = running.length ? offsetX(panel) : hidden ? 0 : -panelWidth;
  for (const r of running) r.cancel();
  // Beside a rail the panel slides under the rail's edge: its own column clips it there and keeps the panel's width
  // while it moves, so the part still on its way out stays in view beside the page.
  const clip = column.querySelector<HTMLElement>(".sidebar-panel");
  if (clip) clip.style.width = `${panelWidth}px`;
  column.setAttribute("data-sliding", "");
  const slide = panel.animate([{ transform: `translateX(${at}px)` }, { transform: `translateX(${hidden ? -panelWidth : 0}px)` }], {
    ...timing,
    fill: "forwards",
  });
  slide.onfinish = () => {
    column.removeAttribute("data-sliding");
    if (clip) clip.style.width = `${hidden ? 0 : panelWidth}px`;
    slide.cancel();
  };
}

/** The sidebar's right edge: drag to resize, click or Enter to collapse, the arrows to resize from the keyboard. The column follows the pointer through `follow`; the width is stored once, when the drag ends. */
export function ResizeEdge({ follow, reset }: { follow: (width: number) => void; reset?: number | undefined }) {
  const { width, setWidth, setCollapsed } = useSidebar();
  const t = useUiText();
  const [hint, setHint] = useState<number | null>(null);
  const hintTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(hintTimer.current), []);
  const [dragging, setDragging] = useState(false);
  const endDrag = useRef<(() => void) | null>(null);
  useEffect(() => () => endDrag.current?.(), []);
  const onPointerDown = useCallback(
    (e: React.PointerEvent<HTMLDivElement>) => {
      if (e.button !== 0) return;
      e.preventDefault();
      endDrag.current?.();
      const handle = e.currentTarget;
      const startX = e.clientX;
      const startW = width;
      let moved = false;
      let last = startW;
      const move = (ev: PointerEvent) => {
        if (!moved && Math.abs(ev.clientX - startX) > 3) {
          moved = true;
          setDragging(true);
          document.body.style.cursor = "col-resize";
          document.body.style.userSelect = "none";
        }
        if (!moved) return;
        last = clampWidth(startW + ev.clientX - startX);
        follow(last);
      };
      const end = () => {
        handle.removeEventListener("pointermove", move);
        handle.removeEventListener("pointerup", up);
        handle.removeEventListener("pointercancel", end);
        if (moved) {
          document.body.style.cursor = "";
          document.body.style.userSelect = "";
        }
        endDrag.current = null;
        setDragging(false);
        if (moved) setWidth(last);
      };
      const up = () => {
        end();
        if (!moved) setCollapsed(true);
      };
      handle.setPointerCapture(e.pointerId);
      handle.addEventListener("pointermove", move);
      handle.addEventListener("pointerup", up);
      handle.addEventListener("pointercancel", end);
      endDrag.current = end;
    },
    [width, setWidth, setCollapsed, follow],
  );
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={t("sidebar.resizeOrCollapse", "Resize sidebar; press Enter to collapse")}
      aria-valuemin={SIDEBAR_MIN}
      aria-valuemax={SIDEBAR_MAX}
      aria-valuenow={width}
      aria-valuetext={`${width} px`}
      tabIndex={0}
      onPointerDown={onPointerDown}
      {...(reset === undefined ? {} : { onDoubleClick: () => setWidth(reset) })}
      onPointerEnter={(e) => {
        const top = Math.round(e.clientY - e.currentTarget.getBoundingClientRect().top);
        clearTimeout(hintTimer.current);
        hintTimer.current = setTimeout(() => setHint(top), HINT_DELAY);
      }}
      onPointerLeave={() => {
        clearTimeout(hintTimer.current);
        setHint(null);
      }}
      onKeyDown={(e) => {
        const to =
          e.key === "ArrowLeft" ? width - 8 : e.key === "ArrowRight" ? width + 8 : e.key === "Home" ? SIDEBAR_MIN : e.key === "End" ? SIDEBAR_MAX : null;
        if (to !== null) {
          e.preventDefault();
          setWidth(clampWidth(to));
        }
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          setCollapsed(true, { animate: false });
        }
      }}
      className="group/edge absolute top-0 right-0 z-10 h-full w-8 cursor-col-resize rounded-pill focus-ring-inset"
    >
      <span aria-hidden className="absolute inset-y-0 right-0 w-1 bg-fg-tertiary opacity-0 transition-control group-hover/edge:opacity-100 forced-line" />
      {hint !== null && !dragging && (
        <span
          aria-hidden
          data-theme="dark"
          className="pointer-events-none absolute left-16 flex w-max flex-col gap-2 rounded-tooltip-lg bg-tooltip px-12 py-8 text-small text-fg-secondary shadow-xs"
          style={{ top: Math.max(8, hint - 24) }}
        >
          <span>{strong(t("sidebar.dragToResize", "**Drag** to resize"))}</span>
          <span>{strong(t("sidebar.clickToCollapse", "**Click** to collapse"))}</span>
        </span>
      )}
    </div>
  );
}

export interface BrandWordmarkProps {
  href?: string | undefined;
  label?: string | undefined;
}

export const BrandWordmark = forwardRef<HTMLAnchorElement | SVGSVGElement, BrandWordmarkProps>(function BrandWordmark({ href, label = "Kaeso" }, ref) {
  const LinkComp = useLinkComponent();
  return href ? (
    <LinkComp
      ref={ref as Ref<HTMLAnchorElement>}
      href={href}
      aria-label={label}
      className="relative -mx-4 flex h-32 items-center rounded-code px-4 text-fg tap-target focus-ring"
    >
      <NavWordmark decorative />
    </LinkComp>
  ) : (
    <NavWordmark ref={ref as Ref<SVGSVGElement>} title={label} className="text-fg" />
  );
});
BrandWordmark.displayName = "BrandWordmark";

const sidebarMenu = lazyModule(() => import("./sidebar-menu.js"), { base: () => import.meta.url });

export function LazyMenu({
  trigger,
  side,
  align = "start",
  width = "row",
  header,
  footer,
  children,
}: {
  trigger: ReactElement;
  side: "top" | "bottom" | "right";
  align?: "start" | "end" | undefined;
  width?: "row" | "auto" | undefined;
  header: ReactNode;
  footer: ReactNode;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [wanted, setWanted] = useState(false);
  const sheet = useContext(SidebarSheetContext);
  const onOpenChange = (next: boolean, reason?: string) => {
    setOpen(next);
    if (!next && reason === "item-press" && sheet && !sheet.peek) sheet.close();
  };
  const mod = useLazyModule(sidebarMenu, wanted || open, () => {
    setWanted(false);
    setOpen(false);
  });
  const [store] = useState(triggerPropsStore);
  const button = useRef<HTMLElement | null>(null);
  const given = (trigger.props as { ref?: Ref<HTMLElement> | undefined }).ref;
  const buttonRef = useMemo(() => mergeRefs(button, given), [given]);
  const pending = open && !mod;
  useEffect(() => whenIdle(() => setWanted(true)), []);
  useEffect(() => {
    if (!pending) return;
    const doc = button.current?.ownerDocument ?? document;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      setOpen(false);
    };
    const onPointerDown = (e: PointerEvent) => {
      if (!button.current?.contains(e.target as Node)) setOpen(false);
    };
    doc.addEventListener("keydown", onKeyDown, true);
    doc.addEventListener("pointerdown", onPointerDown, true);
    return () => {
      doc.removeEventListener("keydown", onKeyDown, true);
      doc.removeEventListener("pointerdown", onPointerDown, true);
    };
  }, [pending]);
  const want = () => setWanted(true);
  const waiting = mod
    ? { ref: buttonRef }
    : {
        ref: buttonRef,
        "aria-haspopup": "menu",
        "aria-expanded": open,
        ...(open ? { "data-popup-open": "" } : {}),
        onPointerEnter: want,
        onFocus: want,
        onClick: () => setOpen((o) => !o),
        onKeyDown: (e: React.KeyboardEvent) => {
          if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
          e.preventDefault();
          setOpen(true);
        },
        onBlur: (e: React.FocusEvent) => {
          if (open && e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) setOpen(false);
        },
      };
  return (
    <>
      <HandedTrigger store={store} merge={mod?.mergeTriggerProps} extra={waiting}>
        {trigger}
      </HandedTrigger>
      {mod && (
        <mod.SidebarMenuRoot
          open={open}
          onOpenChange={onOpenChange}
          triggerProps={store}
          side={side}
          align={align}
          width={width}
          header={header}
          footer={footer}
        >
          {children}
        </mod.SidebarMenuRoot>
      )}
    </>
  );
}
LazyMenu.displayName = "SidebarLazyMenu";

export function useCut(ref: React.RefObject<HTMLElement | null>, enabled: boolean) {
  const [cut, setCut] = useState(false);
  useLayoutEffect(() => {
    const box = ref.current;
    if (!enabled || !box || typeof ResizeObserver === "undefined") return;
    const measure = () => setCut(box.scrollWidth > box.clientWidth);
    measure();
    return observeResize([box], measure);
  }, [ref, enabled]);
  return enabled && cut;
}
