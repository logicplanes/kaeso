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
  useSyncExternalStore,
  type ReactElement,
  type ReactNode,
  type Ref,
} from "react";
import { isPhone } from "../../hooks/use-phone.js";
import { observeResize } from "../../utils/observe-resize.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { useStoredState } from "../../hooks/use-stored-state.js";
import { NavWordmark } from "../logo/nav-wordmark.js";
import { lazyModule, useLazyModule } from "../../utils/lazy-module.js";
import { whenIdle } from "../../utils/when-idle.js";
import { HandedTrigger, triggerPropsStore } from "../tooltip/trigger-props.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { SidebarSheetContext } from "./sidebar-context.js";

export interface SidebarToggleOptions {
  /** Slide the sidebar and the page instead of switching at once; leave it off for keyboard toggles, which never animate. Default `true`. */
  animate?: boolean | undefined;
}

interface SidebarCtx {
  rail: boolean;
  setRail: (v: boolean) => void;
  collapsed: boolean;
  setCollapsed: (v: boolean, options?: SidebarToggleOptions) => void;
  peeking: boolean;
  setPeeking: (v: boolean) => void;
  width: number;
  setWidth: (v: number) => void;
  storageKey: string | undefined;
  shortcut: boolean;
  /** The app's rail stays beside a hidden panel, which then comes over the page from it instead of in a sheet. */
  railed: boolean;
  /** The window has no room for the panel beside the page: it only comes over it, whatever the person chose for a wider one. */
  overlaid: boolean;
  /** The panel over the page was asked for, not only rested on, and stays when the pointer leaves it. */
  held: boolean;
  /** The area whose panel shows over the page while the panel is hidden; undefined for the one the page is in. */
  peekArea: string | undefined;
  /** Shows an area's panel over the page; `stays` keeps it there without a pointer that rests on it. */
  peek: (area?: string, stays?: boolean) => void;
}
const Ctx = createContext<SidebarCtx>({
  rail: false,
  setRail: () => undefined,
  collapsed: false,
  setCollapsed: () => undefined,
  peeking: false,
  setPeeking: () => undefined,
  width: 248,
  setWidth: () => undefined,
  storageKey: undefined,
  shortcut: false,
  railed: false,
  overlaid: false,
  held: false,
  peekArea: undefined,
  peek: () => undefined,
});
export const useSidebar = () => useContext(Ctx);

// Items, groups and the brand only need these two; reading them apart from the rest keeps a collapse,
// a drag or a peek from rendering every row of the sidebar again.
export const LayoutCtx = createContext<{ rail: boolean; storageKey: string | undefined }>({ rail: false, storageKey: undefined });
export const useLayout = () => useContext(LayoutCtx);
export const BarCtx = createContext(false);

export const PhoneBarLead = forwardRef<HTMLSpanElement, { children: ReactNode }>(function PhoneBarLead({ children }, ref) {
  const { storageKey } = useLayout();
  const layout = useMemo(() => ({ rail: false, storageKey }), [storageKey]);
  return (
    <span ref={ref} className="flex min-w-0 flex-1">
      <LayoutCtx.Provider value={layout}>
        <BarCtx.Provider value={true}>{children}</BarCtx.Provider>
      </LayoutCtx.Provider>
    </span>
  );
});
PhoneBarLead.displayName = "PhoneBarLead";
export const SlideCtx = createContext<{ current: boolean }>({ current: false });

export interface SidebarProviderProps {
  children: ReactNode;
  storageKey?: string | undefined;
  defaultRail?: boolean | undefined;
  shortcut?: boolean | undefined;
  /** Hides the sidebar in windows narrower than this many pixels until the person shows or hides it themselves. */
  hideBelow?: number | undefined;
}

// Under this an app's panel would leave the page too little room beside the rail.
const DOCKS_FROM = 960;

const noChange = () => () => undefined;

export function useNarrow(below: number | undefined): boolean {
  const query = below === undefined ? undefined : `(max-width: ${below - 1}px)`;
  const watch = useCallback(
    (change: () => void) => {
      const media = window.matchMedia(query ?? "");
      media.addEventListener("change", change);
      return () => media.removeEventListener("change", change);
    },
    [query],
  );
  return useSyncExternalStore(
    query ? watch : noChange,
    () => !!query && window.matchMedia(query).matches,
    () => false,
  );
}

export function SidebarState({
  railed = false,
  children,
  storageKey,
  defaultRail = false,
  shortcut = true,
  hideBelow,
}: SidebarProviderProps & { railed?: boolean | undefined }) {
  const [rail, setRail] = useStoredState(storageKey ? `${storageKey}:rail` : undefined, defaultRail);
  const [storedWidth, setWidth] = useStoredState(storageKey ? `${storageKey}:width` : undefined, 248);
  const width = clampWidth(storedWidth);
  const [chosen, setCollapsedState] = useStoredState<boolean | null>(storageKey ? `${storageKey}:collapsed` : undefined, null);
  const narrow = useNarrow(hideBelow);
  const overlaid = [useNarrow(DOCKS_FROM), railed].every(Boolean);
  const collapsed = overlaid || (chosen ?? narrow);
  const [peeked, setPeeked] = useState<{ area: string | undefined; held?: boolean } | null>(null);
  // Beside the page again, or hidden there as the person left it.
  if (!overlaid && peeked?.held) setPeeked(null);
  const held = !!peeked?.held;
  const peeking = !!peeked;
  const peekArea = peeked?.area;
  const setPeeking = useCallback((v: boolean) => setPeeked(v ? { area: undefined } : null), []);
  // Another area shows in the panel that is over the page already, however it came there.
  const peek = useCallback((area?: string, stays = false) => setPeeked((was) => ({ area, held: stays || !!was?.held })), []);
  const lastFocus = useRef<HTMLElement | null>(null);
  const slide = useRef(false);
  const setCollapsed = useCallback(
    (v: boolean, options?: SidebarToggleOptions) => {
      const active = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      const leaving = v && !!active?.closest("[data-sidebar-root]") && !active.closest("[data-sidebar-rail]");
      const returning = !v && !!active?.closest("[data-sidebar-expand]");
      if (leaving) lastFocus.current = active;
      slide.current = options?.animate ?? true;
      if (overlaid) setPeeked(v ? null : { area: undefined, held: true });
      else {
        setCollapsedState(v);
        setPeeking(false);
      }
      if (leaving) requestAnimationFrame(() => document.querySelector<HTMLElement>("[data-sidebar-expand]")?.focus());
      if (returning)
        requestAnimationFrame(() => {
          const back = lastFocus.current?.isConnected ? lastFocus.current : null;
          (back ?? document.querySelector<HTMLElement>("[data-sidebar-root] [data-sidebar-collapse]"))?.focus();
        });
    },
    [overlaid, setCollapsedState, setPeeking],
  );
  useEffect(() => {
    if (!shortcut) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "[" || e.defaultPrevented || e.repeat || e.metaKey || (e.ctrlKey && !e.altKey)) return;
      const t = e.target;
      if (t instanceof HTMLElement && (t.isContentEditable || t.closest(TYPING))) return;
      if (document.querySelector('[aria-modal="true"]') || (railed ? isPhone() : !window.matchMedia("(min-width: 1024px)").matches)) return;
      setCollapsed(overlaid ? held : !collapsed, { animate: false });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [collapsed, overlaid, held, railed, setCollapsed, shortcut]);
  const value = useMemo(
    () => ({ rail, setRail, collapsed, setCollapsed, peeking, setPeeking, width, setWidth, storageKey, shortcut, railed, overlaid, held, peekArea, peek }),
    [rail, setRail, collapsed, setCollapsed, peeking, setPeeking, width, setWidth, storageKey, shortcut, railed, overlaid, held, peekArea, peek],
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
SidebarState.displayName = "SidebarState";

export function Provider(props: SidebarProviderProps) {
  return <SidebarState {...props} />;
}
Provider.displayName = "Sidebar.Provider";

const TYPING = 'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="textbox"], [role="combobox"], [role="searchbox"]';

export const SIDEBAR_MIN = 232;
export const SIDEBAR_MAX = 280;
export const SIDEBAR_WIDTH = 248;

export const clampWidth = (v: number) => Math.round(Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, Number.isFinite(v) ? v : 248)));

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
  align,
  width,
  header,
  footer,
  onOpenChange: onChange,
  children,
}: {
  trigger: ReactElement;
  side: "top" | "bottom" | "right";
  align?: "start" | "end" | undefined;
  width?: "row" | "auto" | undefined;
  header: ReactNode;
  footer: ReactNode;
  onOpenChange?: ((open: boolean) => void) | undefined;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(false);
  useEffect(() => onChange?.(open), [open, onChange]);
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
LazyMenu.displayName = "SidebarMenu";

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
