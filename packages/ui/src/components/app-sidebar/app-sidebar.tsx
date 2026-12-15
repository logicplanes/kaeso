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
  type CSSProperties,
  type HTMLAttributes,
  type InputHTMLAttributes,
  type MouseEvent,
  type ReactNode,
  type Ref,
} from "react";
import { Collapsible } from "@base-ui/react/collapsible";
import { cn } from "../../utils/cn.js";
import { observeResize } from "../../utils/observe-resize.js";
import { NewTabNote, useLinkComponent } from "../../utils/link-provider.js";
import { showsText, useHiddenDescription } from "../../utils/hidden-description.js";
import { useStoredState } from "../../hooks/use-stored-state.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useUiText } from "../../i18n/context.js";
import { focusInputOnPress } from "../../utils/field-press.js";
import { Icon, type IconData } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { SidebarFloatingContext, SidebarSheetContext } from "../sidebar/sidebar-context.js";
import { LazyMenu, Provider, ResizeEdge, SidebarSlideContext, slideColumn, useCut, useSidebar } from "../sidebar/sidebar-state.js";

export const KAESO_APP_SIDEBAR_VARIANTS = {
  item: {
    default: {
      classes: "text-fg-secondary hover:bg-fill-2 hover:text-fg active:bg-fill-3",
      description: "A destination: a 28px row across the panel, its 16px icon on the panel's one column, that fills quietly under the pointer",
    },
    active: {
      classes: "bg-fill-3 font-medium text-fg",
      description: "The current page: the same row filled across its width, the label in medium and the icon in the text color",
    },
  },
  area: {
    default: { classes: "text-fg-secondary hover:bg-fill-2 hover:text-fg active:bg-fill-3", description: "An area in the rail: a quiet 32px square" },
    active: { classes: "bg-fill-3 text-fg hover:bg-fill-3", description: "The area the panel shows: the square filled" },
  },
  titleButton: {
    quiet: {
      classes: "rounded-sidebar text-fg-secondary hover:bg-fill-2 hover:text-fg active:bg-fill-3 open:bg-fill-2 open:text-fg",
      description: "The area's menu: a quiet 28px square",
    },
    filled: {
      classes: "rounded-pill bg-fill-2 text-fg shadow-ring hover:bg-fill-3 active:bg-fill-3 open:bg-fill-3",
      description: "The one button that creates: a filled 28px circle with a hairline",
    },
  },
} as const;
export const KAESO_APP_SIDEBAR_DEFAULT_VARIANTS = { item: "default", area: "default", titleButton: "quiet" } as const;

const RAIL = 48;
const DEFAULT_WIDTH = 248;
const reducedMotion = () => typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

export interface AppSidebarProps extends HTMLAttributes<HTMLElement> {
  /** The rail beside the panel (`AppSidebar.Rail`): the app's areas, always there. Hiding the sidebar hides only the panel. */
  rail: ReactNode;
  /** The panel's resize edge (232–280px), remembered; a double-click sets it back to 248px. */
  resizable?: boolean | undefined;
  "aria-label"?: string | undefined;
}

/** The app's navigation in two tiers: a 48px rail of the app's areas, always there, and beside it the panel of the area shown. */
const Root = forwardRef<HTMLElement, AppSidebarProps>(function AppSidebar(
  { rail, resizable = true, className, children, style, "aria-label": ariaLabel, ...props },
  ref,
) {
  const { width, collapsed, setRailed } = useSidebar();
  const slide = useContext(SidebarSlideContext);
  const t = useUiText();
  useLayoutEffect(() => {
    setRailed(true);
    return () => setRailed(false);
  }, [setRailed]);
  const column = useRef<HTMLDivElement | null>(null);
  const clip = useRef<HTMLDivElement | null>(null);
  const panel = useRef<HTMLDivElement | null>(null);
  const navEl = useRef<HTMLElement | null>(null);
  const navRef = useMemo(() => mergeRefs(navEl, ref), [ref]);
  const follow = useCallback((w: number) => {
    if (column.current) column.current.style.width = `${RAIL + w}px`;
    if (clip.current) clip.current.style.width = `${w}px`;
    if (panel.current) panel.current.style.width = `${w}px`;
    navEl.current?.style.setProperty("--k-sidebar-width", `${w}px`);
  }, []);
  const floating = useContext(SidebarFloatingContext);
  const hidden = collapsed && !floating;
  const shown = hidden ? 0 : width;
  const before = useRef({ shown, hidden });
  useLayoutEffect(() => {
    const was = before.current;
    before.current = { shown, hidden };
    const animate = slide.current;
    slide.current = false;
    if (was.hidden === hidden || !animate || reducedMotion() || !column.current || !panel.current) return;
    slideColumn(column.current, panel.current, RAIL + was.shown, RAIL + shown, hidden, width);
  }, [shown, hidden, slide, width]);
  const label = ariaLabel ?? t("sidebar.main", "Main");
  const navStyle = { ["--k-sidebar-width" as string]: `${width}px`, ...style } as CSSProperties;
  if (floating) {
    // In the phone's sheet the rail stands still while the panel beside it scrolls as a whole.
    return (
      <nav
        ref={navRef}
        aria-label={label}
        data-sidebar-root=""
        className={cn("relative flex h-full shrink-0 touch-pan-y bg-panel text-fg", className)}
        style={navStyle}
        {...props}
      >
        {rail}
        <div className="flex h-full w-(--k-sidebar-width) min-w-0 touch-pan-y touch-pinch-zoom flex-col overflow-y-auto overscroll-contain scrollbar-quiet">
          {children}
        </div>
      </nav>
    );
  }
  return (
    <div className="relative flex h-full shrink-0">
      <div ref={column} className="sidebar-motion relative h-full shrink-0" style={{ width: RAIL + shown }}>
        <nav
          ref={navRef}
          aria-label={label}
          data-sidebar-root=""
          className={cn("relative flex h-full text-fg lg:bg-chrome", className)}
          style={navStyle}
          {...props}
        >
          {rail}
          <div
            ref={clip}
            className="sidebar-panel relative h-full shrink-0"
            style={{ width: shown }}
            {...(hidden ? { "data-panel-hidden": "", inert: true, "aria-hidden": true } : {})}
          >
            <div ref={panel} className="flex h-full flex-col" style={{ width }}>
              {children}
            </div>
          </div>
        </nav>
      </div>
      {resizable && !hidden && <ResizeEdge follow={follow} reset={DEFAULT_WIDTH} />}
    </div>
  );
});
Root.displayName = "AppSidebar";

export interface AppSidebarRailProps {
  /** The place at the top, on the panel's title line: the organization, as an `AppSidebar.RailSwitcher`. */
  head?: ReactNode | undefined;
  /** The app's areas, as `AppSidebar.RailItem`s. */
  children?: ReactNode | undefined;
  /** At the bottom: help, a meter and the person. */
  foot?: ReactNode | undefined;
  /** Names the list of areas for screen readers. */
  "aria-label"?: string | undefined;
  className?: string | undefined;
}

/** The 48px column beside the panel: the place on top, the areas 38px apart, help and the person at the foot. It never scrolls, and the arrow keys walk it. */
const Rail = forwardRef<HTMLDivElement, AppSidebarRailProps>(function AppSidebarRail({ head, children, foot, "aria-label": ariaLabel, className }, ref) {
  return (
    <div
      ref={ref}
      data-sidebar-rail=""
      onKeyDown={(e) => {
        // A picture's menu opens on the arrows itself; the rail leaves those to it.
        if ((e.key !== "ArrowDown" && e.key !== "ArrowUp") || e.defaultPrevented || e.altKey || e.metaKey || e.ctrlKey) return;
        const stops = [...e.currentTarget.querySelectorAll<HTMLElement>("a[href], button:not([disabled])")];
        const at = stops.indexOf(e.target as HTMLElement);
        if (at < 0) return;
        e.preventDefault();
        stops[(at + (e.key === "ArrowDown" ? 1 : stops.length - 1)) % stops.length]?.focus();
      }}
      className={cn("flex h-full w-48 shrink-0 flex-col items-center hairline-r", className)}
    >
      <div className="mt-8 flex h-52 shrink-0 items-center justify-center">{head}</div>
      <ul aria-label={ariaLabel} className="flex shrink-0 flex-col items-center gap-6 pt-2">
        {children}
      </ul>
      {foot && <div className="mt-auto flex shrink-0 flex-col items-center gap-6 pt-12 pb-8">{foot}</div>}
    </div>
  );
});
Rail.displayName = "AppSidebar.Rail";

export interface AppSidebarRailItemProps {
  icon: IconData;
  /** The area's name, read by screen readers and shown in the tooltip. */
  label: string;
  href?: string | undefined;
  /** Opens `href` in a new tab and says so, such as the app's documentation. */
  external?: boolean | undefined;
  onClick?: (() => void) | undefined;
  /** The area the panel shows: filled, and a press hides or shows the panel instead of opening the area again. */
  active?: boolean | undefined;
  /** The keys that do the same, shown in the tooltip. */
  shortcut?: string[] | string[][] | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const SQUARE =
  "relative inline-flex size-32 shrink-0 cursor-pointer items-center justify-center rounded-sidebar transition-control press-scale tap-target focus-ring";

/** One of the app's areas in the rail: a 32px square, its name in a tooltip that switches at once while the pointer moves along the rail. */
const RailItem = forwardRef<HTMLElement, AppSidebarRailItemProps>(function AppSidebarRailItem(
  { icon, label, href, external, onClick, active = false, shortcut, className, "data-force": force },
  ref,
) {
  const { collapsed, setCollapsed, shortcut: keys } = useSidebar();
  const t = useUiText();
  const floating = useContext(SidebarFloatingContext);
  const sheet = useContext(SidebarSheetContext);
  const LinkComp = useLinkComponent();
  const toggles = active && !floating;
  const common = {
    className: cn(SQUARE, KAESO_APP_SIDEBAR_VARIANTS.area[active ? "active" : "default"].classes, className),
    ...(force ? { "data-force": force } : {}),
  };
  const glyph = <Icon icon={icon} size="sm" />;
  const el = toggles ? (
    <button
      ref={ref as Ref<HTMLButtonElement>}
      type="button"
      aria-label={label}
      aria-current="true"
      aria-expanded={!collapsed}
      data-sidebar-collapse=""
      onClick={(e) => setCollapsed(!collapsed, { animate: e.detail > 0 })}
      {...common}
    >
      {glyph}
    </button>
  ) : href && external ? (
    <a ref={ref as Ref<HTMLAnchorElement>} href={href} target="_blank" rel="noopener noreferrer" {...common}>
      {glyph}
      <span className="sr-only">{label}</span>
      <NewTabNote />
    </a>
  ) : href ? (
    <LinkComp ref={ref as Ref<HTMLAnchorElement>} href={href} aria-label={label} {...(active ? { "aria-current": "true" } : {})} {...common}>
      {glyph}
    </LinkComp>
  ) : (
    <button
      ref={ref as Ref<HTMLButtonElement>}
      type="button"
      aria-label={label}
      onClick={() => {
        onClick?.();
        if (sheet && !sheet.peek) sheet.close();
      }}
      {...common}
    >
      {glyph}
    </button>
  );
  // Pressing the current area hides or shows the panel, so its tooltip says that rather than the area's name.
  const says = toggles ? (collapsed ? t("sidebar.show", "Show sidebar") : t("sidebar.hide", "Hide sidebar")) : label;
  const tip = toggles && keys ? ["["] : shortcut;
  const item = (
    <Tooltip content={says} side="right" {...(tip ? { shortcut: tip } : {})}>
      {el}
    </Tooltip>
  );
  return external ? item : <li className="flex">{item}</li>;
});
RailItem.displayName = "AppSidebar.RailItem";

export interface AppSidebarRailSwitcherProps {
  /** The 24px picture: the organization's or the person's. */
  avatar: ReactNode;
  /** Who or what it is, read by screen readers and set over the menu. */
  label: ReactNode;
  /** A second word for screen readers, such as the person's role; `danger` marks it, as for an organization scheduled for deletion. */
  caption?: ReactNode | undefined;
  captionTone?: "secondary" | "danger" | undefined;
  /** What opening it does, read after its name, such as "Switch or open settings". */
  "aria-label"?: string | undefined;
  /** Set over the menu's items, such as the person's name and address. */
  header?: ReactNode | undefined;
  /** Where it stands: the place at the top opens its menu down the rail's side, the person at the foot up. */
  at?: "top" | "bottom" | undefined;
  children: ReactNode;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** A picture in the rail that opens a menu beside it: the organization at the top, the person at the foot. */
const RailSwitcher = forwardRef<HTMLButtonElement, AppSidebarRailSwitcherProps>(function AppSidebarRailSwitcher(
  { avatar, label, caption, captionTone = "secondary", "aria-label": ariaLabel, header, at = "top", children, className, "data-force": force },
  ref,
) {
  const t = useUiText();
  const named = showsText(label);
  const hint = ariaLabel ?? t("sidebar.switchOrOpenSettings", "Switch or open settings");
  const purpose = useHiddenDescription(named ? hint : undefined);
  return (
    <>
      <LazyMenu
        side="right"
        align={at === "bottom" ? "end" : "start"}
        width="auto"
        header={header}
        footer={undefined}
        trigger={
          <button
            ref={ref}
            type="button"
            {...(named ? { "aria-describedby": purpose.id } : { "aria-label": hint })}
            {...(force ? { "data-force": force } : {})}
            className={cn(SQUARE, "text-fg hover:bg-fill-2 active:bg-fill-3 open:bg-fill-2", className)}
          >
            <span className="relative flex size-24 shrink-0 items-center justify-center">
              {avatar}
              {captionTone === "danger" && showsText(caption) && (
                <Icon icon={icons.warning} size="xs" className="absolute -right-6 -bottom-6 rounded-pill bg-panel text-danger-text" />
              )}
            </span>
            {named && <span className="sr-only">{label}</span>}
            {showsText(caption) && <span className="sr-only">{caption}</span>}
          </button>
        }
      >
        {children}
      </LazyMenu>
      {purpose.node}
    </>
  );
});
RailSwitcher.displayName = "AppSidebar.RailSwitcher";

// The line shows where rows go under, so it belongs to whichever band touches the list.
const EDGE_ABOVE_LIST = "transition-control data-rows-under:hairline-b-strong";

export interface AppSidebarTitleProps {
  /** The area's name: the organization for the navigation, "Settings" for the settings. */
  children: string;
  /** The area's buttons on the right, as `AppSidebar.TitleButton`s: its quiet menu, then the round button that creates. */
  actions?: ReactNode | undefined;
  className?: string | undefined;
}

/** The panel's title row, on the rail's first line: the area's name, then its own buttons on the right. */
const Title = forwardRef<HTMLDivElement, AppSidebarTitleProps>(function AppSidebarTitle({ children, actions, className }, ref) {
  const floating = useContext(SidebarFloatingContext);
  const name = useRef<HTMLSpanElement>(null);
  const cut = useCut(name, true);
  return (
    <div
      ref={ref}
      className={cn("mt-8 flex h-52 shrink-0 items-center gap-8 pr-12 pl-20", EDGE_ABOVE_LIST, floating && "sticky top-0 z-10 bg-panel", className)}
    >
      <Tooltip content={children} side="bottom" disabled={!cut}>
        {/* 2px above set its 15/22 name on the baseline of the page title beside it (17/24). */}
        <span ref={name} className="min-w-0 flex-1 truncate pt-2 text-body-lg font-medium text-fg">
          {children}
        </span>
      </Tooltip>
      {actions && <span className="flex shrink-0 items-center gap-4">{actions}</span>}
    </div>
  );
});
Title.displayName = "AppSidebar.Title";

export interface AppSidebarTitleButtonProps {
  icon: IconData;
  /** What it does, read by screen readers, and its tooltip when it opens no menu. */
  label: string;
  /** The one button that creates: a filled 28px circle. */
  filled?: boolean | undefined;
  onClick?: (() => void) | undefined;
  /** The menu it opens, as `Menu` items. */
  children?: ReactNode | undefined;
  /** Set over the menu's items. */
  header?: ReactNode | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** A 28px button in the panel's title row: the area's quiet menu, or the round filled button that creates. */
const TitleButton = forwardRef<HTMLButtonElement, AppSidebarTitleButtonProps>(function AppSidebarTitleButton(
  { icon, label, filled = false, onClick, children, header, className, "data-force": force },
  ref,
) {
  const button = (
    <button
      ref={ref}
      type="button"
      aria-label={label}
      {...(force ? { "data-force": force } : {})}
      {...(children ? {} : { onClick })}
      className={cn(
        "relative inline-flex size-28 shrink-0 cursor-pointer items-center justify-center transition-control press-scale tap-target focus-ring",
        KAESO_APP_SIDEBAR_VARIANTS.titleButton[filled ? "filled" : "quiet"].classes,
        className,
      )}
    >
      <Icon icon={icon} size="sm" />
    </button>
  );
  if (!children) return <Tooltip content={label}>{button}</Tooltip>;
  return (
    <LazyMenu side="bottom" align="end" width="auto" header={header} footer={undefined} trigger={button}>
      {children}
    </LazyMenu>
  );
});
TitleButton.displayName = "AppSidebar.TitleButton";

const ROW = "[data-sidebar-row]";
const visibleRows = (scope: HTMLElement) => [...scope.querySelectorAll<HTMLElement>(ROW)].filter((el) => el.getClientRects().length > 0);

// The panel's rows as a tree: up and down walk the rows in view, right opens a folded row or steps into it, left folds an
// open one or steps out to the row that holds it. Tab still reaches every row, so links stay links.
function walkTree(e: React.KeyboardEvent<HTMLElement>) {
  const row = (e.target as HTMLElement).closest<HTMLElement>(ROW);
  if (!row || e.altKey || e.metaKey || e.ctrlKey || e.shiftKey) return;
  const rows = visibleRows(e.currentTarget);
  const at = rows.indexOf(row);
  const expanded = row.getAttribute("aria-expanded");
  let next: HTMLElement | undefined;
  if (e.key === "ArrowDown") next = rows[at + 1];
  else if (e.key === "ArrowUp") next = rows[at - 1];
  else if (e.key === "Home") next = rows[0];
  else if (e.key === "End") next = rows.at(-1);
  else if (e.key === "ArrowRight") {
    if (expanded === "false") row.click();
    else if (expanded === "true") next = rows[at + 1];
    else return;
  } else if (e.key === "ArrowLeft") {
    if (expanded === "true") row.click();
    else {
      const own = row.closest<HTMLElement>("[data-sidebar-fold]");
      const holder = own && own.querySelector(ROW) === row ? own.parentElement?.closest<HTMLElement>("[data-sidebar-fold]") : own;
      next = holder?.querySelector<HTMLElement>(ROW) ?? undefined;
      if (!next) return;
    }
  } else return;
  e.preventDefault();
  next?.focus();
}

/** The panel's list: it scrolls on its own beside the page, draws a line under the title while rows go under it, and walks as a tree with the arrow keys. */
const Content = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(function AppSidebarContent({ className, onKeyDown, ...props }, ref) {
  const floating = useContext(SidebarFloatingContext);
  const own = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
  useEffect(() => {
    const el = own.current;
    if (!el) return;
    let marked: Element | null = null;
    const check = () => {
      const band = el.scrollTop > 1 ? el.previousElementSibling : null;
      if (band === marked) return;
      marked?.removeAttribute("data-rows-under");
      band?.setAttribute("data-rows-under", "");
      marked = band;
    };
    check();
    el.addEventListener("scroll", check, { passive: true });
    const stop = observeResize([el], check);
    return () => {
      el.removeEventListener("scroll", check);
      stop();
      marked?.removeAttribute("data-rows-under");
    };
  }, []);
  // Browsers read touch-action only up to the nearest scroller, so this list leaves sideways drags to the phone's sheet,
  // which closes on a swipe; in the sheet the whole panel scrolls.
  return (
    <div
      ref={refs}
      data-sidebar-list=""
      onKeyDown={(e) => {
        onKeyDown?.(e);
        if (!e.defaultPrevented) walkTree(e);
      }}
      className={cn(
        "flex touch-pan-y touch-pinch-zoom flex-col gap-16 px-12 pt-4 pb-12",
        floating ? "flex-auto" : "min-h-0 flex-1 overflow-y-auto overscroll-contain scrollbar-quiet sidebar-list",
        className,
      )}
      {...props}
    />
  );
});
Content.displayName = "AppSidebar.Content";

const LABEL = "flex h-28 min-w-0 items-center px-8 text-small text-fg-tertiary";

// A fold remembers what the person chose; the one that holds the current page is open from its first paint, whatever was
// remembered, until the person closes it, and leaving it brings back what they chose.
function useFold(id: string | undefined, defaultOpen: boolean, current: boolean) {
  const { storageKey } = useSidebar();
  const [stored, setStored] = useStoredState(storageKey && id ? `${storageKey}:group:${id}` : undefined, defaultOpen);
  const [here, setHere] = useState([current, false]);
  if (here[0] !== current) setHere([current, false]);
  const open = (current && !here[1]) || stored;
  const setOpen = (o: boolean) => {
    setStored(o);
    setHere([current, !o]);
  };
  return [open, setOpen] as const;
}

const FoldMark = ({ className }: { className?: string | undefined }) => (
  <Icon
    icon={icons.fold}
    size="xs"
    className={cn("shrink-0 -rotate-90 text-fg-tertiary transition-transform duration-180 ease-move group-data-panel-open/fold:rotate-0", className)}
  />
);

export interface AppSidebarGroupProps {
  /** The section's muted name; without one the rows stand first, unlabelled. */
  label?: ReactNode | undefined;
  /** Remembers the fold under this id. */
  id?: string | undefined;
  defaultOpen?: boolean | undefined;
  /** `false` keeps the section open, its name plain words. */
  collapsible?: boolean | undefined;
  /** The current page is inside: the section opens by itself. */
  current?: boolean | undefined;
  children: ReactNode;
  className?: string | undefined;
}

/** A section of the panel: its muted name with the triangle after it folds the rows, remembered; unnamed, the rows that come first. */
const Group = forwardRef<HTMLDivElement, AppSidebarGroupProps>(function AppSidebarGroup(
  { label, id, defaultOpen = true, collapsible = true, current = false, children, className },
  ref,
) {
  const [open, setOpen] = useFold(id, defaultOpen, current);
  const labelId = useId();
  if (!label || !collapsible) {
    return (
      <div ref={ref} {...(label ? { role: "group", "aria-labelledby": labelId } : {})} className={cn("flex flex-col", className)}>
        {label && (
          <div id={labelId} className={LABEL}>
            <span className="truncate">{label}</span>
          </div>
        )}
        <ul className={cn("flex flex-col gap-1", label && "pt-3")}>{children}</ul>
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
      data-sidebar-fold=""
      className={cn("flex flex-col", className)}
    >
      <Collapsible.Trigger
        id={labelId}
        data-sidebar-row=""
        className={cn(LABEL, "group/fold w-fit cursor-pointer gap-4 rounded-sidebar transition-control hover:text-fg-secondary focus-ring-inset coarse:h-44")}
      >
        <span className="truncate">{label}</span>
        <FoldMark />
      </Collapsible.Trigger>
      <Collapsible.Panel className="fold-motion">
        <ul className="flex flex-col gap-1 pt-3">{children}</ul>
      </Collapsible.Panel>
    </Collapsible.Root>
  );
});
Group.displayName = "AppSidebar.Group";

// Rows inside a branch sit one step in, so their icons stand on a column of their own.
const DepthCtx = createContext(0);
const DEPTH = ["", "pl-22"] as const;
const ROW_CLASSES =
  "flex h-28 w-full min-w-0 cursor-pointer items-center gap-4 rounded-sidebar px-6 text-left text-body transition-control focus-ring-inset coarse:h-44";

export interface AppSidebarBranchProps {
  /** The row's words, such as a project's name or "More". */
  label: ReactNode;
  icon?: IconData | undefined;
  /** What stands in the icon's place, such as a project's 20px tile. */
  leading?: ReactNode | undefined;
  /** Remembers the fold under this id. */
  id?: string | undefined;
  defaultOpen?: boolean | undefined;
  /** The current page is inside: the branch opens by itself. */
  current?: boolean | undefined;
  /** Its rows continue the list at its own depth, as More does, instead of one step in. */
  flat?: boolean | undefined;
  children: ReactNode;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** A row that holds rows: a project with its pages, or More with the rarely used ones. It folds from the row itself, its triangle after the words. */
const Branch = forwardRef<HTMLLIElement, AppSidebarBranchProps>(function AppSidebarBranch(
  { label, icon, leading, id, defaultOpen = false, current = false, flat = false, children, className, "data-force": force },
  ref,
) {
  const [open, setOpen] = useFold(id, defaultOpen, current);
  const depth = useContext(DepthCtx);
  return (
    <li ref={ref} className={cn("flex flex-col", className)}>
      <Collapsible.Root open={open} onOpenChange={(o: boolean) => setOpen(o)} data-sidebar-fold="" className="flex flex-col">
        <Collapsible.Trigger
          data-sidebar-row=""
          {...(force ? { "data-force": force } : {})}
          className={cn("group/fold", ROW_CLASSES, KAESO_APP_SIDEBAR_VARIANTS.item.default.classes, DEPTH[depth])}
        >
          <span className="flex size-20 shrink-0 items-center justify-center">
            {leading ?? (icon && <Icon icon={icon} size="sm" className="text-fg-secondary transition-control group-hover/fold:text-fg" />)}
          </span>
          <span className="min-w-0 truncate">{label}</span>
          <FoldMark className="group-hover/fold:text-fg-secondary" />
        </Collapsible.Trigger>
        <Collapsible.Panel className="fold-motion">
          <DepthCtx.Provider value={flat ? depth : Math.min(depth + 1, DEPTH.length - 1)}>
            <ul className="flex flex-col gap-1 pt-1">{children}</ul>
          </DepthCtx.Provider>
        </Collapsible.Panel>
      </Collapsible.Root>
    </li>
  );
});
Branch.displayName = "AppSidebar.Branch";

export interface AppSidebarItemProps {
  children: ReactNode;
  icon?: IconData | undefined;
  /** What stands in the icon's place, such as a picture. */
  leading?: ReactNode | undefined;
  href?: string | undefined;
  onClick?: ((e: MouseEvent<HTMLElement>) => void) | undefined;
  /** The current page: filled across the row, its name in medium. */
  active?: boolean | undefined;
  /** A number on the right, tabular and muted. */
  count?: number | undefined;
  /** A short word beside the label in a soft pill, such as "New". */
  tag?: ReactNode | undefined;
  /** A quieter row that closes a list, such as "All projects". */
  quiet?: boolean | undefined;
  /** The keys that open it, shown in its tooltip when its name is cut. */
  shortcut?: string[] | string[][] | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** A destination: one 28px row, its 16px icon on the panel's column, filled across its width when current. It comes into view when it becomes current. */
const Item = forwardRef<HTMLElement, AppSidebarItemProps>(function AppSidebarItem(
  { children, icon, leading, href, onClick, active, count, tag, quiet, shortcut, className, "data-force": force },
  ref,
) {
  const LinkComp = useLinkComponent();
  const sheet = useContext(SidebarSheetContext);
  const depth = useContext(DepthCtx);
  const label = useRef<HTMLSpanElement>(null);
  const row = useRef<HTMLLIElement>(null);
  const cut = useCut(label, true);
  useEffect(() => {
    if (active) row.current?.scrollIntoView?.({ block: "nearest" });
  }, [active]);
  const classes = cn(
    "group/si",
    ROW_CLASSES,
    KAESO_APP_SIDEBAR_VARIANTS.item[active ? "active" : "default"].classes,
    quiet && !active && "text-fg-tertiary",
    DEPTH[depth],
    className,
  );
  const inner = (
    <>
      <span className="flex size-20 shrink-0 items-center justify-center">
        {leading ??
          (icon && <Icon icon={icon} size="sm" className={cn("transition-control group-hover/si:text-fg", active ? "text-fg" : "text-fg-secondary")} />)}
      </span>
      <span ref={label} className="min-w-0 truncate">
        {children}
      </span>
      {tag && (
        <span className="ms-4 inline-flex h-20 shrink-0 items-center rounded-pill bg-fill-2 px-6 text-caption font-regular text-fg-secondary">{tag}</span>
      )}
      <span className="flex-1" />
      {count !== undefined && <span className={cn("min-w-16 text-right text-small tabular", active ? "text-fg" : "text-fg-tertiary")}>{count}</span>}
    </>
  );
  const common = {
    className: classes,
    "data-sidebar-row": "",
    ...(active ? { "aria-current": "page" as const } : {}),
    ...(force ? { "data-force": force } : {}),
  };
  const el = href ? (
    <LinkComp ref={ref as Ref<HTMLAnchorElement>} href={href} {...common} {...(onClick ? { onClick } : {})}>
      {inner}
    </LinkComp>
  ) : (
    <button
      ref={ref as Ref<HTMLButtonElement>}
      type="button"
      {...common}
      onClick={(e) => {
        onClick?.(e);
        if (sheet && !sheet.peek && !e.defaultPrevented) sheet.close();
      }}
    >
      {inner}
    </button>
  );
  return (
    <li ref={row} className="flex">
      <Tooltip content={children} side="right" disabled={!cut} {...(shortcut ? { shortcut } : {})}>
        {el}
      </Tooltip>
    </li>
  );
});
Item.displayName = "AppSidebar.Item";

export interface AppSidebarFilterProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "size" | "type" | "placeholder" | "className"> {
  /** What the field filters, read by screen readers and shown while it is empty, such as "Search settings". */
  label: string;
  /** Empties the field: Escape does it too, and a clear button shows while it holds text. */
  onClear?: (() => void) | undefined;
  className?: string | undefined;
}

/** A field under the title that filters the panel's rows, such as the settings by name. */
const Filter = forwardRef<HTMLInputElement, AppSidebarFilterProps>(function AppSidebarFilter({ label, onClear, value, onKeyDown, className, ...props }, ref) {
  const t = useUiText();
  const input = useRef<HTMLInputElement | null>(null);
  const refs = useMemo(() => mergeRefs(input, ref), [ref]);
  const filled = value !== undefined && String(value) !== "";
  return (
    <div className={cn("shrink-0 px-12 pb-8", EDGE_ABOVE_LIST)}>
      <div
        onMouseDown={focusInputOnPress}
        className={cn(
          "flex h-32 w-full min-w-0 cursor-text items-center gap-8 rounded-sidebar pr-6 pl-8 text-body bg-fill-1 shadow-ring text-fg-secondary transition-control hover:bg-fill-2 has-focus-visible:bg-fill-2 has-focus-visible:text-fg has-focus-visible:shadow-control-selected coarse:h-44",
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
          className="min-w-0 flex-1 bg-transparent text-ellipsis text-fg outline-none placeholder:text-fg-secondary"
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
Filter.displayName = "AppSidebar.Filter";

/** Rows of the panel's shape while its destinations load. */
const Loading = forwardRef<HTMLDivElement, { rows?: number | undefined }>(function AppSidebarLoading({ rows = 3 }, ref) {
  const t = useUiText();
  return (
    <div ref={ref} role="status" aria-label={t("sidebar.loading", "Loading navigation")} aria-busy className="flex flex-col gap-1">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="flex h-28 items-center gap-4 px-6">
          <Skeleton className="mx-2 size-16 rounded-pill" />
          <Skeleton className="h-12 rounded-pill" style={{ width: `${48 + ((i * 37) % 40)}%` }} />
        </div>
      ))}
    </div>
  );
});
Loading.displayName = "AppSidebar.Loading";

export const AppSidebar = Object.assign(Root, {
  Provider,
  Rail,
  RailItem,
  RailSwitcher,
  Title,
  TitleButton,
  Content,
  Group,
  Branch,
  Item,
  Filter,
  Loading,
});
