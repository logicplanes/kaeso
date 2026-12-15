import type * as React from "react";
import {
  createContext,
  forwardRef,
  useCallback,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type HTMLAttributes,
  type InputHTMLAttributes,
  type MouseEvent,
  type ReactElement,
  type ReactNode,
  type Ref,
} from "react";
import { Collapsible } from "@base-ui/react/collapsible";
import { DISCLOSURE_TRIGGER, DisclosureChevron } from "../collapsible/disclosure.js";
import { cn } from "../../utils/cn.js";
import { holdResizes, observeResize } from "../../utils/observe-resize.js";
import { NewTabNote, useLinkComponent } from "../../utils/link-provider.js";
import { showsText, useHiddenDescription } from "../../utils/hidden-description.js";
import { useStoredState } from "../../hooks/use-stored-state.js";
import { SidebarFloatingContext, SidebarSheetContext } from "./sidebar-context.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Kbd } from "../kbd/kbd.js";
import { icons } from "../../icons/vocabulary.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { NavWordmark } from "../logo/nav-wordmark.js";
import { lazyModule, useLazyModule } from "../../utils/lazy-module.js";
import { whenIdle } from "../../utils/when-idle.js";
import { HandedTrigger, triggerPropsStore } from "../tooltip/trigger-props.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useUiText } from "../../i18n/context.js";
import { focusInputOnPress } from "../../utils/field-press.js";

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

export const KAESO_SIDEBAR_VARIANTS = {
  mode: {
    expanded: { classes: "w-(--k-sidebar-width)", description: "264px by default, resizable between 232 and 280" },
    rail: { classes: "w-60", description: "60px: 40px squares centred, labels in tooltips" },
  },
  item: {
    default: {
      classes: "text-fg-secondary hover:bg-fill-2 hover:text-fg active:bg-fill-3",
      description: "A destination: a 32px row across the sidebar, its icon on the sidebar's one line, that fills quietly under the pointer",
    },
    active: {
      classes: "bg-fill-3 font-medium text-fg",
      description: "The current page: the same row filled across its width, the label in medium and the icon in the text color",
    },
  },
  caption: {
    secondary: { classes: "text-fg-secondary", description: "A quiet second line under the switcher's label (default)" },
    danger: { classes: "text-danger-text", description: "A second line that warns: the organization is scheduled for deletion" },
  },
  switcher: {
    place: {
      classes: "h-36 pr-4 pl-6 text-body-lg font-medium",
      description: "The place at the head: its 24px picture, its name and the up and down chevron right after it (default)",
    },
    person: {
      classes: "h-40 pr-8 pl-8 text-body-lg",
      description: "The person at the foot, one row: a 24px avatar, the name, a quiet second word such as the role after a dot, and the chevron",
    },
  },
  footer: {
    row: { classes: "min-h-52 items-center gap-8", description: "Controls side by side, such as the theme and the language (default)" },
    stack: {
      classes: "flex-col items-stretch gap-6 hairline-t",
      description: "Under a hairline, bands one under the other: at most one plate such as a meter, then the person",
    },
  },
} as const;
export const KAESO_SIDEBAR_DEFAULT_VARIANTS = {
  mode: "expanded",
  item: "default",
  caption: "secondary",
  switcher: "place",
  footer: "row",
} as const;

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
}
const Ctx = createContext<SidebarCtx>({
  rail: false,
  setRail: () => undefined,
  collapsed: false,
  setCollapsed: () => undefined,
  peeking: false,
  setPeeking: () => undefined,
  width: 264,
  setWidth: () => undefined,
  storageKey: undefined,
  shortcut: false,
});
export const useSidebar = () => useContext(Ctx);

// Items, groups and the brand only need these two; reading them apart from the rest keeps a collapse,
// a drag or a peek from rendering every row of the sidebar again.
const LayoutCtx = createContext<{ rail: boolean; storageKey: string | undefined }>({ rail: false, storageKey: undefined });
/** The sidebar's layout for parts that live in their own module: whether it is a rail. */
export const useSidebarLayout = () => useContext(LayoutCtx);
const useLayout = useSidebarLayout;
const SlideCtx = createContext<{ current: boolean }>({ current: false });

export interface SidebarProviderProps {
  children: ReactNode;
  storageKey?: string | undefined;
  defaultRail?: boolean | undefined;
  shortcut?: boolean | undefined;
}

export function Provider({ children, storageKey, defaultRail = false, shortcut = true }: SidebarProviderProps) {
  const [rail, setRail] = useStoredState(storageKey ? `${storageKey}:rail` : undefined, defaultRail);
  const [storedWidth, setWidth] = useStoredState(storageKey ? `${storageKey}:width` : undefined, 264);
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
      if (leaving) requestAnimationFrame(() => document.querySelector<HTMLElement>("[data-sidebar-expand]")?.focus());
      if (returning)
        requestAnimationFrame(() => {
          const back = lastFocus.current?.isConnected ? lastFocus.current : null;
          (back ?? document.querySelector<HTMLElement>("[data-sidebar-root] [data-sidebar-collapse]"))?.focus();
        });
    },
    [setCollapsedState],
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
    () => ({ rail, setRail, collapsed, setCollapsed, peeking, setPeeking, width, setWidth, storageKey, shortcut }),
    [rail, setRail, collapsed, setCollapsed, peeking, width, setWidth, storageKey, shortcut],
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

export interface SidebarProps extends HTMLAttributes<HTMLElement> {
  resizable?: boolean | undefined;
  "aria-label"?: string | undefined;
}

const TYPING = 'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="textbox"], [role="combobox"], [role="searchbox"]';

const HINT_DELAY = 500;

export const SIDEBAR_MIN = 232;
export const SIDEBAR_MAX = 280;

const clampWidth = (v: number) => Math.round(Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, Number.isFinite(v) ? v : 264)));

const reducedMotion = () => typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
const offsetX = (el: HTMLElement) => {
  const transform = getComputedStyle(el).transform;
  return !transform || transform === "none" || typeof DOMMatrixReadOnly === "undefined" ? 0 : new DOMMatrixReadOnly(transform).m41;
};
const ms = (v: string) => (parseFloat(v) || 0) * (/\ds\s*$/.test(v) ? 1000 : 1);

// The column changes size once and the sidebar and the page slide into place on the compositor: animating the
// column's width instead lays the whole page out again, and runs every resize observer in it, on every frame.
function slideColumn(column: HTMLElement, panel: HTMLElement, from: number, to: number, hidden: boolean, panelWidth: number) {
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
  column.setAttribute("data-sliding", "");
  const slide = panel.animate([{ transform: `translateX(${at}px)` }, { transform: `translateX(${hidden ? -panelWidth : 0}px)` }], {
    ...timing,
    fill: "forwards",
  });
  slide.onfinish = () => {
    column.removeAttribute("data-sliding");
    slide.cancel();
  };
}

const Root = forwardRef<HTMLElement, SidebarProps>(function Sidebar({ resizable = true, className, children, style, "aria-label": ariaLabel, ...props }, ref) {
  const { rail, width, setWidth, collapsed, setCollapsed } = useSidebar();
  const slide = useContext(SlideCtx);
  const t = useUiText();
  const [hint, setHint] = useState<number | null>(null);
  const hintTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(hintTimer.current), []);
  const [dragging, setDragging] = useState(false);
  const endDrag = useRef<(() => void) | null>(null);
  useEffect(() => () => endDrag.current?.(), []);
  const column = useRef<HTMLDivElement | null>(null);
  const panel = useRef<HTMLDivElement | null>(null);
  const navEl = useRef<HTMLElement | null>(null);
  const navRef = useMemo(() => mergeRefs(navEl, ref), [ref]);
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
      // The column follows the pointer by itself; React hears of the width once, when the drag ends.
      const follow = (w: number) => {
        if (column.current) column.current.style.width = `${w}px`;
        if (panel.current) panel.current.style.width = `${w}px`;
        navEl.current?.style.setProperty("--k-sidebar-width", `${w}px`);
      };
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
    [width, setWidth, setCollapsed],
  );
  const floating = useContext(SidebarFloatingContext);
  const hidden = collapsed && !floating;
  const shown = hidden ? 0 : rail ? 60 : width;
  const before = useRef({ shown, hidden });
  useLayoutEffect(() => {
    const was = before.current;
    before.current = { shown, hidden };
    const animate = slide.current;
    slide.current = false;
    if (was.hidden === hidden || !animate || reducedMotion() || !column.current || !panel.current) return;
    slideColumn(column.current, panel.current, was.shown, shown, hidden, rail ? 60 : width);
  }, [shown, hidden, slide, rail, width]);
  const nav = (
    <nav
      ref={navRef}
      aria-label={ariaLabel ?? t("sidebar.main", "Main")}
      data-rail={rail || undefined}
      data-sidebar-root=""
      className={cn(
        "relative flex h-full shrink-0 flex-col text-fg",
        floating ? "touch-pan-y touch-pinch-zoom overflow-y-auto overscroll-contain bg-panel scrollbar-quiet" : "bg-panel lg:bg-chrome",
        rail ? KAESO_SIDEBAR_VARIANTS.mode.rail.classes : KAESO_SIDEBAR_VARIANTS.mode.expanded.classes,
        className,
      )}
      style={{ ["--k-sidebar-width" as string]: `${width}px`, ...style }}
      {...props}
    >
      {children}
    </nav>
  );
  if (floating) return nav;
  return (
    <div className="relative flex h-full shrink-0">
      <div
        ref={column}
        className="sidebar-motion relative h-full shrink-0"
        style={{ width: shown }}
        {...(hidden ? { "data-collapsed": "", inert: true, "aria-hidden": true } : {})}
      >
        <div ref={panel} className="h-full" style={{ width: rail ? 60 : width }}>
          {nav}
        </div>
      </div>
      {resizable && !rail && !hidden && (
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
      )}
    </div>
  );
});
Root.displayName = "Sidebar";

// The line shows where rows go under, so it belongs to whichever band touches the list (Sidebar.Content marks it):
// drawn by the head, it would run along the top of a search that stands under the switcher.
const EDGE_ABOVE_LIST = "transition-control data-rows-under:hairline-b-strong";
const EDGE_BELOW_LIST = "transition-control data-rows-under:hairline-t-strong";

const Header = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(function SidebarHeader({ className, ...props }, ref) {
  const floating = useContext(SidebarFloatingContext);
  return (
    <div
      ref={ref}
      className={cn("mt-8 flex h-52 shrink-0 items-center gap-4 px-8", EDGE_ABOVE_LIST, floating && "sticky top-0 z-10 bg-panel", className)}
      {...props}
    />
  );
});
Header.displayName = "Sidebar.Header";

export interface SidebarBrandProps {
  /** What stands in the wordmark's place, such as the switcher of the place the app is in. */
  lead?: ReactNode | undefined;
  href?: string | undefined;
  label?: string | undefined;
  children?: ReactNode | undefined;
  className?: string | undefined;
}

// Beside a place's name the head's own actions take 28px, so a name of about fifteen letters still shows whole.
const HeadCtx = createContext(false);

const Brand = forwardRef<HTMLDivElement, SidebarBrandProps>(function SidebarBrand({ lead, href, label = "Kaeso", children, className }, ref) {
  const { rail } = useLayout();
  if (lead) {
    return (
      <Header ref={ref} className={cn(rail ? (children ? "h-auto min-h-52 flex-col justify-center py-6" : "justify-center") : "gap-0 px-8", className)}>
        <span className={cn("flex min-w-0", !rail && "flex-1")}>{lead}</span>
        {children && (
          <span className={cn("flex shrink-0 items-center", rail && "flex-col gap-4")}>
            <HeadCtx.Provider value={!rail}>{children}</HeadCtx.Provider>
          </span>
        )}
      </Header>
    );
  }
  if (rail) {
    return (
      <Header ref={ref} className={cn("justify-center px-0", className)}>
        {children}
      </Header>
    );
  }
  return (
    <Header ref={ref} className={cn("justify-between pr-16 pl-28", className)}>
      <BrandWordmark href={href} label={label} />
      {children && <span className="flex items-center">{children}</span>}
    </Header>
  );
});
Brand.displayName = "Sidebar.Brand";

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

function LazyMenu({
  trigger,
  side,
  header,
  footer,
  children,
}: {
  trigger: ReactElement;
  side: "top" | "bottom";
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
        <mod.SidebarMenuRoot open={open} onOpenChange={onOpenChange} triggerProps={store} side={side} header={header} footer={footer}>
          {children}
        </mod.SidebarMenuRoot>
      )}
    </>
  );
}
LazyMenu.displayName = "Sidebar.Menu";

export interface SidebarSwitcherProps {
  avatar: ReactNode;
  label: ReactNode;
  trailing?: ReactNode | undefined;
  caption?: ReactNode | undefined;
  captionTone?: keyof typeof KAESO_SIDEBAR_VARIANTS.caption | undefined;
  children: ReactNode;
  header?: ReactNode | undefined;
  footer?: ReactNode | undefined;
  /** Where the menu opens: above a switcher at the foot, below one at the top. */
  side?: "top" | "bottom" | undefined;
  /** `place` heads the sidebar with the place's picture and an up and down chevron; `person` closes it with the signed-in person, a second line such as their role, and a more button. */
  variant?: keyof typeof KAESO_SIDEBAR_VARIANTS.switcher | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const Switcher = forwardRef<HTMLButtonElement, SidebarSwitcherProps>(function SidebarSwitcher(
  {
    avatar,
    label,
    trailing,
    caption,
    captionTone = "secondary",
    children,
    header,
    footer,
    side = "top",
    variant = "place",
    "aria-label": ariaLabel,
    className,
    "data-force": force,
  },
  ref,
) {
  const { rail } = useLayout();
  const t = useUiText();
  const hasCaption = showsText(caption);
  const named = showsText(label);
  const person = variant === "person";
  const hint = ariaLabel ?? (person ? t("sidebar.accountMenu", "Open the account menu") : t("sidebar.switchOrOpenSettings", "Switch or open settings"));
  const purpose = useHiddenDescription(named ? hint : undefined);
  return (
    <>
      <LazyMenu
        side={side}
        header={header}
        footer={footer}
        trigger={
          <button
            ref={ref}
            type="button"
            {...(named ? { "aria-describedby": purpose.id } : { "aria-label": hint })}
            {...(force ? { "data-force": force } : {})}
            className={cn(
              "group/sw flex w-full min-w-0 cursor-pointer items-center rounded-sidebar text-left text-fg transition-control press-scale hover:bg-fill-2 active:bg-fill-3 open:bg-fill-2 focus-ring-inset",
              KAESO_SIDEBAR_VARIANTS.switcher[variant].classes,
              person ? "gap-8 coarse:h-44" : "gap-8 coarse:h-44",
              !person && hasCaption && !rail && "h-44",
              rail && "mx-auto size-40 justify-center px-0",
              className,
            )}
          >
            <span className="relative flex size-24 shrink-0 items-center justify-center">
              {avatar}
              {rail && hasCaption && captionTone === "danger" && (
                <Icon icon={icons.warning} size="xs" className="absolute -right-6 -bottom-6 rounded-pill bg-panel text-danger-text" />
              )}
            </span>
            {!rail &&
              (person ? (
                <span className="flex min-w-0 flex-1 items-center gap-6">
                  <PersonName label={label} caption={hasCaption ? caption : undefined} />
                  {trailing}
                  <Icon icon={icons.unfold} size="xs" className="shrink-0 text-fg-tertiary transition-control group-hover/sw:text-fg-secondary" />
                </span>
              ) : (
                // 2px above set its 15/22 name on the baseline of the page title beside it (17/24).
                <span className={cn("flex min-w-0 flex-1 items-center gap-4", !hasCaption && "pt-2")}>
                  <SwitcherName label={label} caption={hasCaption ? caption : undefined} captionTone={captionTone} fit />
                  {trailing}
                  <Icon icon={icons.unfold} size="xs" className="shrink-0 text-fg-tertiary transition-control group-hover/sw:text-fg-secondary" />
                </span>
              ))}
            {rail && named && <span className="sr-only">{label}</span>}
            {rail && hasCaption && <span className="sr-only">{caption}</span>}
          </button>
        }
      >
        {children}
      </LazyMenu>
      {purpose.node}
    </>
  );
});
Switcher.displayName = "Sidebar.Switcher";

export interface SidebarPlaceProps {
  avatar: ReactNode;
  label: string;
  children?: ReactNode | undefined;
  href?: string | undefined;
  header?: ReactNode | undefined;
  footer?: ReactNode | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const Place = forwardRef<HTMLElement, SidebarPlaceProps>(function SidebarPlace(
  { avatar, label, children, href, header, footer, "aria-label": ariaLabel, className, "data-force": force },
  ref,
) {
  const { rail } = useLayout();
  const t = useUiText();
  const LinkComp = useLinkComponent();
  const named = showsText(label);
  const hint = children ? (ariaLabel ?? t("sidebar.switchPlace", "Switch project")) : ariaLabel;
  const purpose = useHiddenDescription(named ? hint : undefined);
  const naming = named ? (purpose.id ? { "aria-describedby": purpose.id } : {}) : hint ? { "aria-label": hint } : {};
  const classes = cn(
    "group/place flex h-32 w-full min-w-0 items-center gap-8 rounded-sidebar px-8 text-left text-body-lg font-medium text-fg",
    (children || href) && "cursor-pointer transition-control press-scale hover:bg-fill-2 active:bg-fill-3 open:bg-fill-2 focus-ring-inset coarse:h-44",
    rail && "mx-auto size-40 justify-center px-0",
    className,
  );
  const inner = (
    <>
      <span className="flex size-20 shrink-0 items-center justify-center">{avatar}</span>
      {rail ? (
        <span className="sr-only">{label}</span>
      ) : (
        <span className="flex min-w-0 flex-1 items-center gap-6">
          <PlaceName label={label} />
          {children && <Icon icon={icons.unfold} size="xs" className="shrink-0 text-fg-tertiary transition-control group-hover/place:text-fg-secondary" />}
        </span>
      )}
    </>
  );
  const common = { className: classes, ...(force ? { "data-force": force } : {}) };
  if (children) {
    return (
      <>
        <LazyMenu
          side="bottom"
          header={header}
          footer={footer}
          trigger={
            <button ref={ref as Ref<HTMLButtonElement>} type="button" {...naming} {...common}>
              {inner}
            </button>
          }
        >
          {children}
        </LazyMenu>
        {purpose.node}
      </>
    );
  }
  const el = href ? (
    <LinkComp ref={ref as Ref<HTMLAnchorElement>} href={href} {...naming} {...common}>
      {inner}
    </LinkComp>
  ) : (
    <div ref={ref as Ref<HTMLDivElement>} {...common}>
      {inner}
    </div>
  );
  return (
    <>
      {rail ? (
        <Tooltip content={label} side="right">
          {el}
        </Tooltip>
      ) : (
        el
      )}
      {href && purpose.node}
    </>
  );
});
Place.displayName = "Sidebar.Place";

function useCut(ref: React.RefObject<HTMLElement | null>, enabled: boolean) {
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

function SwitcherName({
  label,
  caption,
  captionTone,
  fit = false,
}: {
  label: ReactNode;
  caption: ReactNode | undefined;
  captionTone: keyof typeof KAESO_SIDEBAR_VARIANTS.caption;
  fit?: boolean | undefined;
}) {
  const name = useRef<HTMLSpanElement>(null);
  const under = useRef<HTMLSpanElement>(null);
  const column = useRef<HTMLSpanElement>(null);
  const cut = useCut(name, true);
  const captionCut = useCut(under, caption !== undefined);
  const shown = cut || captionCut;
  const [past, setPast] = useState(0);
  // The whole name opens beside the switcher, past its chevron, rather than over it.
  useLayoutEffect(() => {
    const anchor = (caption === undefined ? name : column).current;
    const button = anchor?.closest("button");
    if (shown && anchor && button) setPast(Math.max(0, button.getBoundingClientRect().right - anchor.getBoundingClientRect().right));
  }, [shown, caption]);
  if (caption === undefined) {
    return (
      <Tooltip content={label} side="right" sideOffset={8 + past} disabled={!shown}>
        <span ref={name} className={cn("min-w-0 truncate", !fit && "flex-1")}>
          {label}
        </span>
      </Tooltip>
    );
  }
  return (
    <Tooltip
      content={
        <span className="flex flex-col gap-2">
          <span>{label}</span>
          <span className="font-regular text-fg-secondary">{caption}</span>
        </span>
      }
      side="right"
      sideOffset={8 + past}
      shape="multiline"
      disabled={!shown}
    >
      <span ref={column} className={cn("flex min-w-0 flex-col", !fit && "flex-1")}>
        <span ref={name} className="truncate">
          {label}
        </span>
        <span ref={under} className={cn("truncate text-caption font-regular", KAESO_SIDEBAR_VARIANTS.caption[captionTone].classes)}>
          {caption}
        </span>
      </span>
    </Tooltip>
  );
}

function PersonName({ label, caption }: { label: ReactNode; caption: ReactNode | undefined }) {
  const ref = useRef<HTMLSpanElement>(null);
  const cut = useCut(ref, true);
  return (
    <Tooltip content={caption === undefined ? label : <>{label} · {caption}</>} side="right" disabled={!cut}>
      <span ref={ref} className="min-w-0 truncate font-medium text-fg">
        {label}
        {caption !== undefined && <span className="font-regular text-fg-tertiary"> · {caption}</span>}
      </span>
    </Tooltip>
  );
}

function PlaceName({ label }: { label: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const cut = useCut(ref, true);
  return (
    <Tooltip content={label} side="right" disabled={!cut}>
      <span ref={ref} className="min-w-0 truncate">
        {label}
      </span>
    </Tooltip>
  );
}

const Content = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(function SidebarContent({ className, ...props }, ref) {
  const { rail } = useLayout();
  const floating = useContext(SidebarFloatingContext);
  const own = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
  useEffect(() => {
    const el = own.current;
    if (!el) return;
    const marked: (Element | null)[] = [];
    const mark = (...bands: (Element | null)[]) =>
      bands.forEach((band, i) => {
        if (marked[i] === band) return;
        marked[i]?.removeAttribute("data-rows-under");
        band?.setAttribute("data-rows-under", "");
        marked[i] = band;
      });
    const check = () =>
      mark(el.scrollTop > 1 ? el.previousElementSibling : null, el.scrollHeight - el.scrollTop - el.clientHeight > 1 ? el.nextElementSibling : null);
    check();
    el.addEventListener("scroll", check, { passive: true });
    let stop = observeResize([el, ...el.children], check);
    // The rows change with the place and as data loads while the scroller keeps its size, so the rows in it now are
    // the ones to watch; otherwise a short list keeps the lines a long one before it needed.
    const rows =
      typeof MutationObserver === "undefined"
        ? null
        : new MutationObserver(() => {
            stop();
            stop = observeResize([el, ...el.children], check);
            check();
          });
    rows?.observe(el, { childList: true });
    return () => {
      el.removeEventListener("scroll", check);
      rows?.disconnect();
      stop();
      mark(null, null);
    };
  }, []);
  // Browsers read touch-action only up to the nearest scroller, so this list has to leave sideways drags to the
  // phone sheet around it, which closes on a swipe. In the sheet the whole sidebar scrolls, its foot after the list.
  return (
    <div
      ref={refs}
      data-sidebar-list=""
      className={cn(
        "flex touch-pan-y touch-pinch-zoom flex-col gap-16 pt-4 pb-8",
        floating ? "flex-auto" : "min-h-0 flex-1 overflow-y-auto overscroll-contain scrollbar-quiet sidebar-list",
        rail ? "px-10" : "px-8",
        className,
      )}
      {...props}
    />
  );
});
Content.displayName = "Sidebar.Content";

export interface SidebarFooterProps extends HTMLAttributes<HTMLDivElement> {
  /** `row` sets controls side by side, such as the theme and the language; `stack` sets bands under a hairline: at most one plate such as a meter, then the person. */
  layout?: keyof typeof KAESO_SIDEBAR_VARIANTS.footer | undefined;
}

const Footer = forwardRef<HTMLDivElement, SidebarFooterProps>(function SidebarFooter({ layout = "row", className, ...props }, ref) {
  const { rail } = useLayout();
  const stack = layout === "stack";
  return (
    <div
      ref={ref}
      className={cn(
        "mb-8 flex shrink-0 py-8",
        stack ? KAESO_SIDEBAR_VARIANTS.footer.stack.classes : cn(KAESO_SIDEBAR_VARIANTS.footer.row.classes, "sidebar-foot", EDGE_BELOW_LIST),
        rail ? cn("justify-center gap-4", stack ? "items-center px-10" : "flex-col-reverse px-8") : stack ? "px-8" : "px-12",
        className,
      )}
      {...props}
    />
  );
});
Footer.displayName = "Sidebar.Footer";

export interface SidebarFootRowProps {
  /** The person's switcher and at most one action beside it. */
  children: ReactNode;
  className?: string | undefined;
}

/** One row at the foot: the person, and at most one quiet action on its right; a rail stacks the action over the person. */
const FootRow = forwardRef<HTMLDivElement, SidebarFootRowProps>(function SidebarFootRow({ children, className }, ref) {
  const { rail } = useLayout();
  return (
    <div ref={ref} className={cn("flex min-w-0 items-center gap-4", rail && "flex-col-reverse", className)}>
      {children}
    </div>
  );
});
FootRow.displayName = "Sidebar.FootRow";

export interface SidebarGroupProps {
  label?: ReactNode | undefined;
  id?: string | undefined;
  defaultOpen?: boolean | undefined;
  collapsible?: boolean | undefined;
  current?: boolean | undefined;
  /** One quiet control at the right of the label, such as a filter or an add button. */
  action?: ReactNode | undefined;
  children: ReactNode;
  className?: string | undefined;
}

const GROUP_LABEL = "flex h-28 min-w-0 items-center px-8 text-small text-fg-tertiary";

const Group = forwardRef<HTMLDivElement, SidebarGroupProps>(function SidebarGroup(
  { label, id, defaultOpen = true, collapsible = true, current = false, action, children, className },
  ref,
) {
  const { storageKey, rail } = useLayout();
  const [stored, setStored] = useStoredState(storageKey && id ? `${storageKey}:group:${id}` : undefined, defaultOpen);
  // The group that holds the current page is open from its first paint, whatever was remembered, until the person
  // closes it; leaving it brings back what they chose.
  const [here, setHere] = useState([current, false]);
  if (here[0] !== current) setHere([current, false]);
  const open = (current && !here[1]) || stored;
  const setOpen = (o: boolean) => {
    setStored(o);
    setHere([current, !o]);
  };
  const labelId = useId();
  if (!label || !collapsible || rail) {
    const named = !!label && !rail;
    return (
      <div ref={ref} {...(named ? { role: "group", "aria-labelledby": labelId } : {})} className={cn("flex flex-col", className)}>
        {named && (
          <div className="flex items-center justify-between">
            <div id={labelId} className={GROUP_LABEL}>
              <span className="truncate">{label}</span>
            </div>
            {action}
          </div>
        )}
        <ul className={cn("flex flex-col gap-2", named && "pt-2")}>{children}</ul>
      </div>
    );
  }
  return (
    <Collapsible.Root
      ref={ref}
      open={open}
      onOpenChange={(o: boolean) => setOpen(o)}
      role="group"
      aria-labelledby={labelId}
      className={cn("flex flex-col", className)}
    >
      <div className="flex items-center justify-between">
        <Collapsible.Trigger
          id={labelId}
          className={cn(
            GROUP_LABEL,
            "group/fold cursor-pointer gap-4 rounded-sidebar transition-control hover:text-fg-secondary focus-ring-inset coarse:h-44",
          )}
        >
          <span className="truncate">{label}</span>
          <Icon icon={icons.chevronRight} size="xs" className="shrink-0 transition-transform duration-180 ease-move group-data-panel-open/fold:rotate-90" />
        </Collapsible.Trigger>
        {action}
      </div>
      <Collapsible.Panel className="fold-motion">
        <ul className="flex flex-col gap-2 pt-2">{children}</ul>
      </Collapsible.Panel>
    </Collapsible.Root>
  );
});
Group.displayName = "Sidebar.Group";

export interface SidebarItemProps {
  children: ReactNode;
  icon?: IconData | undefined;
  leading?: ReactNode | undefined;
  href?: string | undefined;
  /** Opens `href` in a new tab, marked with an arrow and named so for screen readers: for pages outside the app, such as its documentation. */
  external?: boolean | undefined;
  onClick?: ((e: MouseEvent<HTMLElement>) => void) | undefined;
  active?: boolean | undefined;
  count?: number | undefined;
  /** A short word beside the label in a soft pill, such as "New". */
  tag?: ReactNode | undefined;
  /** A quieter row that closes a list, such as "View all": muted words on the labels' line. */
  quiet?: boolean | undefined;
  trailing?: ReactNode | undefined;
  depth?: 0 | 1 | 2 | undefined;
  shortcut?: string[] | string[][] | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const DEPTH = ["", "pl-36", "pl-64"] as const;

const Item = forwardRef<HTMLElement, SidebarItemProps>(function SidebarItem(
  { children, icon, leading, href, external, onClick, active, count, tag, quiet, trailing, depth = 0, shortcut, className, "data-force": force },
  ref,
) {
  const { rail } = useLayout();
  const LinkComp = useLinkComponent();
  const sheet = useContext(SidebarSheetContext);
  const label = useRef<HTMLSpanElement>(null);
  const cut = useCut(label, !rail);
  const activate = (e: MouseEvent<HTMLElement>) => {
    onClick?.(e);
    if (sheet && !sheet.peek && !href && !e.defaultPrevented) sheet.close();
  };
  const classes = cn(
    "group/si flex h-32 w-full min-w-0 cursor-pointer items-center gap-8 rounded-sidebar px-8 text-left text-body-lg transition-control press-scale focus-ring-inset coarse:h-44",
    active ? KAESO_SIDEBAR_VARIANTS.item.active.classes : KAESO_SIDEBAR_VARIANTS.item.default.classes,
    quiet && !active && "text-fg-tertiary",
    !rail && DEPTH[depth],
    rail && "mx-auto size-40 justify-center px-0",
    className,
  );
  const inner = (
    <>
      {(leading || icon || quiet) && (
        <span className="flex size-20 shrink-0 items-center justify-center">
          {leading ?? (icon && <Icon icon={icon} size="sm" className={cn("transition-control group-hover/si:text-fg", active ? "text-fg" : "text-fg-secondary")} />)}
        </span>
      )}
      {rail ? (
        <span className="sr-only">{children}</span>
      ) : tag ? (
        <span className="flex min-w-0 flex-1 items-center gap-8">
          <span ref={label} className="min-w-0 truncate">
            {children}
          </span>
          <span className="inline-flex h-20 shrink-0 items-center rounded-pill bg-fill-2 px-6 text-caption font-regular text-fg-secondary">{tag}</span>
        </span>
      ) : (
        <span ref={label} className="min-w-0 flex-1 truncate">
          {children}
        </span>
      )}
      {!rail && count !== undefined && <span className={cn("min-w-16 text-right text-small tabular", active ? "text-fg" : "text-fg-tertiary")}>{count}</span>}
      {!rail && trailing}
      {!rail && external && (
        <Icon icon={icons.externalLink} size="xs" className="shrink-0 text-fg-tertiary transition-control group-hover/si:text-fg-secondary" />
      )}
      {external && <NewTabNote />}
    </>
  );
  const common = {
    className: classes,
    ...(active ? { "aria-current": "page" as const } : {}),
    ...(force ? { "data-force": force } : {}),
  };
  const el = href ? (
    external ? (
      <a ref={ref as React.Ref<HTMLAnchorElement>} href={href} target="_blank" rel="noopener noreferrer" {...common} {...(onClick ? { onClick } : {})}>
        {inner}
      </a>
    ) : (
      <LinkComp ref={ref as React.Ref<HTMLAnchorElement>} href={href} {...common} {...(onClick ? { onClick } : {})}>
        {inner}
      </LinkComp>
    )
  ) : (
    <button ref={ref as React.Ref<HTMLButtonElement>} type="button" {...common} onClick={activate}>
      {inner}
    </button>
  );
  return (
    <li className="flex">
      <Tooltip content={children} side="right" disabled={!rail && !cut} {...(rail && shortcut ? { shortcut } : {})}>
        {el}
      </Tooltip>
    </li>
  );
});
Item.displayName = "Sidebar.Item";


const BackLink = forwardRef<HTMLAnchorElement, { href: string; children?: ReactNode | undefined; className?: string | undefined }>(function SidebarBackLink(
  { href, children, className },
  ref,
) {
  const { rail } = useLayout();
  const LinkComp = useLinkComponent();
  const t = useUiText();
  const label = children ?? t("sidebar.backToApp", "Back to app");
  const link = (
    <LinkComp
      ref={ref}
      href={href}
      className={cn(
        "group/back flex h-32 w-full min-w-0 flex-1 items-center gap-8 rounded-sidebar px-8 text-body-lg transition-control press-scale focus-ring-inset coarse:h-44",
        KAESO_SIDEBAR_VARIANTS.item.default.classes,
        rail && "mx-auto size-40 flex-none justify-center px-0",
        className,
      )}
    >
      <span className="flex size-20 shrink-0 items-center justify-center">
        <Icon icon={icons.chevronLeft} size="sm" className="text-fg-secondary transition-control group-hover/back:text-fg" />
      </span>
      <span className={rail ? "sr-only" : "min-w-0 truncate"}>{label}</span>
    </LinkComp>
  );
  return rail ? (
    <Tooltip content={label} side="right">
      {link}
    </Tooltip>
  ) : (
    link
  );
});
BackLink.displayName = "Sidebar.BackLink";

const Loading = forwardRef<HTMLDivElement, { rows?: number | undefined }>(function SidebarLoading({ rows = 5 }, ref) {
  const t = useUiText();
  return (
    <div ref={ref} role="status" aria-label={t("sidebar.loading", "Loading navigation")} aria-busy className="flex flex-col gap-2">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="flex h-32 items-center gap-8 px-8">
          <Skeleton className="mx-2 size-16 rounded-pill" />
          <Skeleton className="h-12 rounded-pill" style={{ width: `${48 + ((i * 37) % 40)}%` }} />
        </div>
      ))}
    </div>
  );
});
Loading.displayName = "Sidebar.Loading";

export type SidebarActionProps = {
  /** The action's icon; it stands alone, so the label names it. */
  icon: IconData;
  /** The action's name, read by screen readers and shown in its tooltip. */
  label: string;
  /** The keys that do the same, shown in the tooltip. */
  shortcut?: string[] | undefined;
  onClick?: (() => void) | undefined;
  /** Makes the action a link, such as to the app's documentation. */
  href?: string | undefined;
  /** Opens `href` in a new tab and says so to screen readers. */
  external?: boolean | undefined;
  className?: string | undefined;
};

const Action = forwardRef<HTMLButtonElement, SidebarActionProps>(function SidebarAction({ icon, label, shortcut, onClick, href, external, className }, ref) {
  const { rail } = useLayout();
  const head = useContext(HeadCtx);
  const sheet = useContext(SidebarSheetContext);
  const LinkComp = useLinkComponent();
  const activate = () => {
    onClick?.();
    if (sheet && !sheet.peek) sheet.close();
  };
  const classes = cn(
    "relative inline-flex shrink-0 cursor-pointer items-center justify-center rounded-sidebar text-fg-secondary transition-control press-scale tap-target hover:bg-fill-2 hover:text-fg active:bg-fill-3 focus-ring",
    head ? "size-28" : "size-32",
    className,
  );
  const glyph = <Icon icon={icon} size="sm" />;
  const el = href ? (
    external ? (
      <a ref={ref as Ref<HTMLAnchorElement>} href={href} target="_blank" rel="noopener noreferrer" className={classes}>
        {glyph}
        <span className="sr-only">{label}</span>
        <NewTabNote />
      </a>
    ) : (
      <LinkComp ref={ref as Ref<HTMLAnchorElement>} href={href} aria-label={label} className={classes}>
        {glyph}
      </LinkComp>
    )
  ) : (
    <button ref={ref} type="button" aria-label={label} onClick={activate} className={classes}>
      {glyph}
    </button>
  );
  return (
    <Tooltip content={label} {...(shortcut ? { shortcut } : {})} {...(rail ? { side: "right" as const } : {})}>
      {el}
    </Tooltip>
  );
});
Action.displayName = "Sidebar.Action";

const Search = forwardRef<HTMLButtonElement, Omit<SidebarActionProps, "icon">>(function SidebarSearch({ label, shortcut, onClick, className }, ref) {
  const { rail } = useLayout();
  const sheet = useContext(SidebarSheetContext);
  if (rail) {
    return (
      <div className={cn("flex shrink-0 justify-center pb-8", EDGE_ABOVE_LIST)}>
        <Action ref={ref} icon={icons.search} label={label} shortcut={shortcut} onClick={onClick} className={className} />
      </div>
    );
  }
  return (
    <div className={cn("shrink-0 px-8 pb-8", EDGE_ABOVE_LIST)}>
      <button
        ref={ref}
        type="button"
        onClick={() => {
          onClick?.();
          if (sheet && !sheet.peek) sheet.close();
        }}
        className={cn(
          "flex h-32 w-full min-w-0 cursor-pointer items-center gap-10 rounded-sidebar pr-8 pl-10 text-left text-body-lg bg-fill-1 shadow-ring text-fg-secondary transition-control hover:bg-fill-2 hover:text-fg active:bg-fill-3 focus-ring-inset coarse:h-44",
          className,
        )}
      >
        <Icon icon={icons.search} size="sm" className="shrink-0" />
        <span className="min-w-0 flex-1 truncate">{label}</span>
        {shortcut && (
          <span aria-hidden className="flex shrink-0 coarse:hidden">
            <Kbd keys={shortcut} />
          </span>
        )}
      </button>
    </div>
  );
});
Search.displayName = "Sidebar.Search";

export interface SidebarFilterProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "size" | "type" | "placeholder" | "className"> {
  /** What the field filters, read by screen readers and shown while it is empty, such as "Search settings". */
  label: string;
  /** Empties the field: Escape does it too, and a clear button shows while it holds text. */
  onClear?: (() => void) | undefined;
  className?: string | undefined;
}

const Filter = forwardRef<HTMLInputElement, SidebarFilterProps>(function SidebarFilter({ label, onClear, value, onKeyDown, className, ...props }, ref) {
  const { rail } = useLayout();
  const t = useUiText();
  const input = useRef<HTMLInputElement | null>(null);
  const refs = useMemo(() => mergeRefs(input, ref), [ref]);
  if (rail) return null;
  const filled = value !== undefined && String(value) !== "";
  return (
    <div className={cn("shrink-0 px-8 pb-8", EDGE_ABOVE_LIST)}>
      <div
        onMouseDown={focusInputOnPress}
        className={cn(
          "flex h-32 w-full min-w-0 cursor-text items-center gap-10 rounded-sidebar pr-6 pl-10 text-body-lg bg-fill-1 shadow-ring text-fg-secondary transition-control hover:bg-fill-2 has-focus-visible:bg-fill-2 has-focus-visible:text-fg has-focus-visible:shadow-control-selected coarse:h-44",
          className,
        )}
      >
        <Icon icon={icons.search} size="sm" className="pointer-events-none shrink-0" />
        <input
          ref={refs}
          type="search"
          aria-label={label}
          placeholder={label}
          autoComplete="off"
          spellCheck={false}
          value={value}
          onKeyDown={(e) => {
            if (e.key === "Escape" && filled && onClear) {
              e.stopPropagation();
              onClear();
            }
            onKeyDown?.(e);
          }}
          className="min-w-0 flex-1 bg-transparent font-medium text-ellipsis text-fg outline-none placeholder:text-fg-secondary"
          {...props}
        />
        {filled && onClear && (
          <button
            type="button"
            aria-label={t("searchInput.clear", "Clear search")}
            onClick={() => {
              onClear();
              input.current?.focus();
            }}
            className="relative inline-flex size-24 shrink-0 cursor-pointer items-center justify-center rounded-pill text-fg-tertiary transition-control tap-target hover:bg-fill-3 hover:text-fg focus-ring"
          >
            <Icon icon={icons.close} size="xs" />
          </button>
        )}
      </div>
    </div>
  );
});
Filter.displayName = "Sidebar.Filter";

const CollapseToggle = forwardRef<HTMLButtonElement, { className?: string | undefined }>(function SidebarCollapseToggle({ className }, ref) {
  const { collapsed, setCollapsed, shortcut } = useSidebar();
  const sheet = useContext(SidebarSheetContext);
  const head = useContext(HeadCtx);
  const t = useUiText();
  const label = sheet
    ? sheet.peek
      ? t("sidebar.keepOpen", "Keep sidebar open")
      : t("sidebar.closeNavigation", "Close navigation")
    : collapsed
      ? t("sidebar.expand", "Expand sidebar")
      : t("sidebar.collapse", "Collapse sidebar");
  const onClick = (e: MouseEvent<HTMLButtonElement>) => {
    if (sheet?.peek) setCollapsed(false, { animate: false });
    else if (sheet) sheet.close();
    else setCollapsed(!collapsed, { animate: e.detail > 0 });
  };
  return (
    <Tooltip content={label} {...(shortcut && !(sheet && !sheet.peek) ? { shortcut: ["["] } : {})}>
      <button
        ref={ref}
        type="button"
        data-sidebar-collapse=""
        aria-label={label}
        {...(sheet ? {} : { "aria-expanded": !collapsed })}
        onClick={onClick}
        className={cn(
          "relative inline-flex cursor-pointer items-center justify-center rounded-sidebar text-fg-secondary transition-control press-scale tap-target hover:bg-fill-2 hover:text-fg active:bg-fill-3 focus-ring",
          head ? "size-28" : "size-32",
          className,
        )}
      >
        <Icon icon={icons.sidebar} size="sm" />
      </button>
    </Tooltip>
  );
});
CollapseToggle.displayName = "Sidebar.CollapseToggle";

const RailToggle = forwardRef<HTMLButtonElement, { className?: string | undefined }>(function SidebarRailToggle({ className }, ref) {
  const { rail, setRail } = useSidebar();
  const t = useUiText();
  const label = t("sidebar.iconsOnly", "Icons only");
  return (
    <Tooltip content={label} side="right">
      <button
        ref={ref}
        type="button"
        aria-label={label}
        aria-pressed={rail}
        onClick={() => setRail(!rail)}
        className={cn(
          "relative inline-flex size-32 cursor-pointer items-center justify-center rounded-sidebar text-fg-secondary transition-control tap-target hover:bg-fill-2 hover:text-fg active:bg-fill-3 aria-pressed:bg-fill-2 aria-pressed:text-fg aria-pressed:hover:bg-fill-3 focus-ring",
          className,
        )}
      >
        <Icon icon={icons.sidebar} size="sm" />
      </button>
    </Tooltip>
  );
});
RailToggle.displayName = "Sidebar.RailToggle";

export const Sidebar = Object.assign(Root, {
  Provider,
  Header,
  Brand,
  Switcher,
  Place,
  Content,
  Footer,
  FootRow,
  Group,
  Item,
  BackLink,
  Action,
  Search,
  Filter,
  Loading,
  RailToggle,
  CollapseToggle,
});
