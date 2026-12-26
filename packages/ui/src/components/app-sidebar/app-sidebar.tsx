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
  type MouseEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
  type Ref,
  type RefObject,
} from "react";
import { cn } from "../../utils/cn.js";
import { observeResize } from "../../utils/observe-resize.js";
import { NewTabNote, useLinkComponent } from "../../utils/link-provider.js";
import { useHiddenDescription } from "../../utils/hidden-description.js";
import { useStoredState } from "../../hooks/use-stored-state.js";
import { lazyModule, useLazyModule } from "../../utils/lazy-module.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { whenIdle } from "../../utils/when-idle.js";
import { useUiText } from "../../i18n/context.js";
import { Icon, type IconData } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { SidebarFloatingContext, SidebarSheetContext } from "../sidebar/sidebar-context.js";
import { SidebarState, SlideCtx, useCut, useSidebar, type SidebarProviderProps } from "../sidebar/sidebar-state.js";
import { MenuButton } from "../sidebar/sidebar-menu-button.js";
import { CollapseToggle as Toggle } from "../sidebar/sidebar-toggle.js";

export const KAESO_APP_SIDEBAR_VARIANTS = {
  area: {
    default: {
      classes: "text-fg-tertiary hover:bg-fill-2 hover:text-fg active:bg-fill-3 open:bg-fill-2 open:text-fg",
      description: "An area in the rail: a quiet 36px tile",
    },
    shown: { classes: "bg-fill-1 text-fg", description: "An area whose pages the panel shows while the pointer rests there" },
    active: { classes: "bg-fill-2 text-fg", description: "The area the panel shows: the tile and its icon filled" },
  },
  item: {
    default: { classes: "text-fg hover:bg-fill-1 active:bg-fill-2", description: "A destination: a 30px row, its 16px icon on the panel's one column" },
    active: { classes: "bg-fill-2 text-fg", description: "The current page: the row and its icon filled, across the panel's width" },
    quiet: { classes: "text-fg-tertiary hover:bg-fill-1 hover:text-fg active:bg-fill-2", description: "A row that closes a list, such as “All projects”" },
  },
} as const;
export const KAESO_APP_SIDEBAR_DEFAULT_VARIANTS = { area: "default", item: "default" } as const;

// The rail's width is `--k-rail-width`, which an app around the console may set.
const withRail = (panel: number) => `calc(var(--k-rail-width) + ${panel}px)`;
const noop = () => undefined;

interface LeftArea {
  /** The pages the picture is of. */
  of: HTMLElement;
  copy: HTMLElement;
  scrolled: number;
}
const listOf = (pages: Element) => pages.querySelector("[data-sidebar-list]");

/**
 * The pages of one area. The next one's fade in over a still picture of them, so the panel is never bare in between and a row
 * both have stands still. A picture, since the rows themselves would follow the next page and lose their mark.
 */
function Pages({ arrives, left, children }: { arrives: boolean; left: RefObject<LeftArea | null>; children: ReactNode }) {
  const own = useRef<HTMLDivElement | null>(null);
  useLayoutEffect(() => {
    const el = own.current!;
    const was = left.current;
    left.current = null;
    const motion = el.getAnimations?.() ?? [];
    // React runs this once more for pages that stay, in development and after hiding them: those have no pages before them. And
    // bars of a sidebar that still loaded would only be there longer.
    const under = was && was.of !== el && motion.length && !was.copy.querySelector(".animate-skeleton") ? was.copy : null;
    if (under) {
      under.className = "absolute inset-0 -z-10 flex flex-col";
      under.inert = true;
      under.setAttribute("aria-hidden", "true");
      for (const named of under.querySelectorAll("[id]")) named.removeAttribute("id");
      el.parentElement!.append(under);
      const list = listOf(under);
      if (list) list.scrollTop = was!.scrolled;
      void Promise.allSettled(motion.map((m) => m.finished)).then(() => under.remove());
    }
    return () => {
      // It goes with the pages it lies under, also when these leave before they have faded in.
      under?.remove();
      // They are still in the page here, as they were last seen.
      left.current = { of: el, copy: el.cloneNode(true) as HTMLElement, scrolled: listOf(el)?.scrollTop ?? 0 };
    };
  }, [left]);
  return (
    <div ref={own} className={cn("flex min-h-0 flex-1 flex-col", arrives && "area-over")}>
      {children}
    </div>
  );
}

/** Holds the sidebar's state: whether its panel is hidden, and its width. `hideBelow` hides the panel in a narrow window until the person chooses. */
const Provider = (props: SidebarProviderProps) => <SidebarState railed {...props} />;
Provider.displayName = "AppSidebar.Provider";

const feel = lazyModule(() => import("./app-sidebar-feel.js"), { base: () => import.meta.url });

const AreaCtx = createContext<{ area: string | undefined; shown: string | undefined }>({ area: undefined, shown: undefined });

export interface AppSidebarProps extends Omit<HTMLAttributes<HTMLElement>, "children"> {
  /** The area the page is in, by the `area` of its rail item. */
  area: string;
  /** The address of the page on screen. When it changes, a panel that lies over the page goes. */
  page?: string | undefined;
  rail: ReactNode;
  /** The panel of an area: its `AppSidebar.Title`, then `AppSidebar.Content`. It is asked for the area the pointer rests on, too. */
  panel: (area: string) => ReactNode;
  resizable?: boolean | undefined;
  "aria-label"?: string | undefined;
}

const Root = forwardRef<HTMLElement, AppSidebarProps>(function AppSidebar(
  { area, page, rail, panel: content, resizable = true, className, style, "aria-label": ariaLabel, ...props },
  ref,
) {
  const { width, collapsed, peeking, peekArea } = useSidebar();
  const slide = useContext(SlideCtx);
  const t = useUiText();
  const column = useRef<HTMLDivElement | null>(null);
  const panel = useRef<HTMLDivElement | null>(null);
  const navEl = useRef<HTMLElement | null>(null);
  const navRef = useMemo(() => mergeRefs(navEl, ref), [ref]);
  const follow = useCallback((w: number) => {
    if (column.current) column.current.style.width = withRail(w);
  }, []);
  const floating = useContext(SidebarFloatingContext);
  const hidden = collapsed && !floating;
  const over = hidden && peeking;
  // Resting on another area shows its pages before a click, in the card or, with the panel hidden, over the page.
  const shownArea = (peeking && peekArea) || area;
  const areas = useMemo(() => ({ area, shown: shownArea }), [area, shownArea]);
  const [idle, setIdle] = useState(false);
  useEffect(() => whenIdle(() => setIdle(true)), []);
  const mod = useLazyModule(feel, idle);
  const shown = hidden ? 0 : width;
  const before = useRef({ shown, hidden });
  useLayoutEffect(() => {
    const was = before.current;
    before.current = { shown, hidden };
    const animate = slide.current;
    slide.current = false;
    if (was.hidden !== hidden && animate && column.current && panel.current) mod?.slide(column.current, panel.current, was.shown, shown, hidden, width);
  }, [shown, hidden, slide, width, mod]);
  // The first area is simply there; the next ones arrive.
  const left = useRef<LeftArea | null>(null);
  const [last, setLast] = useState({ area: shownArea, arrives: false });
  if (last.area !== shownArea) setLast({ area: shownArea, arrives: true });
  const pages = (
    <Pages key={shownArea} arrives={last.arrives} left={left}>
      {content(shownArea)}
    </Pages>
  );
  const nav = (
    <AreaCtx.Provider value={areas}>
      <nav
        ref={navRef}
        aria-label={ariaLabel ?? t("sidebar.main", "Main")}
        data-sidebar-root=""
        className={cn("relative flex h-full bg-chrome text-fg", !floating && "w-full", className)}
        style={{ ["--k-sidebar-width" as string]: `${width}px`, ...style } as CSSProperties}
        onKeyDownCapture={mod?.onSidebarKey}
        {...props}
      >
        {rail}
        {/* Sections, not divs: older apps for Mac pad the div that holds the collapse button. */}
        {floating ? (
          <section className="relative isolate flex h-full w-(--k-sidebar-width) min-w-0 flex-col bg-side">{pages}</section>
        ) : (
          <section
            className="app-sidebar-panel relative my-8 flex min-w-0 flex-1"
            data-sidebar-panel=""
            data-panel-hidden={hidden ? "" : undefined}
            data-panel-over={over ? "" : undefined}
            {...(hidden && !over && { inert: true, "aria-hidden": true })}
          >
            <div
              ref={panel}
              className={cn("relative isolate flex h-full shrink-0 flex-col bg-side", over ? "rounded-panel shadow-raised" : "rounded-l-panel shadow-panel")}
              style={{ width: hidden ? width : "100%" }}
            >
              {pages}
            </div>
          </section>
        )}
      </nav>
    </AreaCtx.Provider>
  );
  if (floating) return nav;
  return (
    <div className={cn("relative flex h-full shrink-0", over && "z-30")}>
      <div
        ref={column} // Hidden it is collapsed, as a sidebar without a rail says it: installed apps for Mac read this to name their button and
        // their menu's entry.
        data-collapsed={hidden ? "" : undefined}
        className={cn("sidebar-motion relative h-full shrink-0", over && "app-sidebar-over")}
        style={{ width: withRail(shown) }}
      >
        {nav}
      </div>
      {resizable && mod && <mod.Feel nav={navEl} panel={panel} area={area} page={page} hidden={hidden} follow={follow} />}
    </div>
  );
});
Root.displayName = "AppSidebar";

export interface AppSidebarRailProps {
  /** The place at the top, as an `AppSidebar.RailSwitcher`; a line parts it from what follows. */
  head?: ReactNode | undefined;
  /** The app's areas and what works everywhere, such as search, as `AppSidebar.RailItem`s. */
  children?: ReactNode | undefined;
  /** At the bottom: help and the person. */
  foot?: ReactNode | undefined;
  className?: string | undefined;
}

/** The narrow column beside the panel. */
const Rail = forwardRef<HTMLDivElement, AppSidebarRailProps>(function AppSidebarRail({ head, children, foot, className }, ref) {
  return (
    <div ref={ref} data-sidebar-rail="" className={cn("app-rail flex h-full shrink-0 flex-col items-center", className)}>
      {/* In a low window this part scrolls; the person at the foot stays in sight. */}
      <div className="flex min-h-0 w-full flex-1 flex-col items-center gap-4 overflow-y-auto overscroll-contain pt-16 pb-8 scrollbar-none">
        {/* Half of the room beside the line is padding: the app for Mac hides the line and sets the gaps, and the place still stands apart. */}
        {head && <div className={cn("flex flex-col items-center gap-2", children && "pb-4")}>{head}</div>}
        {head && children && <span aria-hidden className="h-1 w-20 shrink-0 bg-line forced-line" />}
        {children && <div className={cn("flex flex-col items-center gap-2", head && "pt-4")}>{children}</div>}
      </div>
      {foot && <div className="flex shrink-0 flex-col items-center gap-2 pb-16">{foot}</div>}
    </div>
  );
});
Rail.displayName = "AppSidebar.Rail";

const TILE =
  "relative inline-flex size-36 shrink-0 cursor-pointer items-center justify-center rounded-sidebar transition-control focus-ring-inset coarse:size-44";

export interface AppSidebarRailItemProps {
  icon: IconData;
  /** The area's name, read by screen readers and shown in the tooltip. */
  label: string;
  href?: string | undefined;
  /** Opens `href` in a new tab and says so, such as the app's documentation. */
  external?: boolean | undefined;
  onClick?: (() => void) | undefined;
  /** The area this leads to, as `AppSidebar` names it: marked while the page is in it, and pressing it then hides or shows the panel. */
  area?: string | undefined;
  /** A word for something that waits there, such as "New": a dot on the tile, the word in the tooltip and for screen readers. */
  mark?: string | undefined;
  /** The keys that do the same, shown in the tooltip. */
  shortcut?: string[] | string[][] | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const RailItem = forwardRef<HTMLElement, AppSidebarRailItemProps>(function AppSidebarRailItem(
  { icon, label, href, external, onClick, area, mark, shortcut, className, "data-force": force },
  ref,
) {
  const { collapsed, setCollapsed, peek, peeking, setPeeking, overlaid, held } = useSidebar();
  const t = useUiText();
  const [rests, setRests] = useState(false);
  const floating = useContext(SidebarFloatingContext);
  const sheet = useContext(SidebarSheetContext);
  const at = useContext(AreaCtx);
  const LinkComp = useLinkComponent();
  const active = !!area && area === at.area;
  // On a phone the area whose pages the sheet shows is the chosen one.
  const chosen = floating ? !!area && area === at.shown : active;
  const says = mark ? t("sidebar.marked", "{name}: {mark}", { name: label, mark }) : label;
  // The press says whether it is a finger's: WebKit calls the click that follows a mouse's. A key's click, or a script's, has
  // no press of its own (`detail` 0), so one that never became a click counts for nothing.
  const finger = useRef(false);
  const toggles = (e: MouseEvent<HTMLElement>) => {
    const touched = finger.current && e.detail > 0;
    finger.current = false;
    if (!area || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    if (floating) {
      // On a phone an area shows its pages in the sheet; a page then leaves it.
      if (!sheet || sheet.peek) return;
      e.preventDefault();
      peek(area);
    } else if (collapsed && area !== at.shown && touched) {
      // A finger can't rest on the area to see its pages: the first press shows them, and the next one goes there.
      e.preventDefault();
      peek(area, overlaid);
    } else if (active) {
      e.preventDefault();
      // A panel that already lies over the page has nowhere to slide in from.
      setCollapsed(overlaid ? held : !collapsed, { animate: e.detail > 0 && !(collapsed && peeking) });
    } else if (collapsed && touched) setPeeking(false);
  };
  const common = {
    className: cn(TILE, "press-tile", KAESO_APP_SIDEBAR_VARIANTS.area[chosen ? "active" : area && area === at.shown ? "shown" : "default"].classes, className),
    ...(area
      ? {
          "data-area": area,
          onPointerDown: (e: ReactPointerEvent<HTMLElement>) => (finger.current = e.pointerType === "touch"),
          onPointerEnter: (e: ReactPointerEvent<HTMLElement>) => setRests(e.pointerType !== "touch"),
          onPointerLeave: () => setRests(false),
        }
      : {}),
    ...(active ? { "aria-current": "true" as const, ...(floating ? {} : { "aria-expanded": !collapsed }) } : {}),
    ...(force ? { "data-force": force } : {}),
  };
  const inner = (
    <>
      <Icon icon={icon} size="sm" filled={chosen} />
      <span className="sr-only">{says}</span>
      {mark && <span aria-hidden className="absolute top-8 right-8 size-6 rounded-pill bg-info" />}
      {external && <NewTabNote />}
    </>
  );
  const el =
    href && external ? (
      <a ref={ref as Ref<HTMLAnchorElement>} href={href} target="_blank" rel="noopener noreferrer" {...common}>
        {inner}
      </a>
    ) : href ? (
      <LinkComp ref={ref as Ref<HTMLAnchorElement>} href={href} {...common} onClick={toggles}>
        {inner}
      </LinkComp>
    ) : (
      <button
        ref={ref as Ref<HTMLButtonElement>}
        type="button"
        onClick={() => {
          onClick?.();
          if (sheet && !sheet.peek) sheet.close();
        }}
        {...common}
      >
        {inner}
      </button>
    );
  return (
    // An area's pages, brought up by the pointer or already shown, say what it is, and a tooltip would cover the first of them.
    <Tooltip
      content={says}
      side="right"
      sideOffset={14}
      disabled={!!area && !floating && (rests ? !active || collapsed : active && !collapsed)}
      {...(shortcut ? { shortcut } : {})}
    >
      {el}
    </Tooltip>
  );
});
RailItem.displayName = "AppSidebar.RailItem";

export interface AppSidebarRailSwitcherProps {
  /** The 24px picture: the organization's or the person's. */
  avatar: ReactNode;
  /** Who or what it is, read by screen readers and shown in the tooltip. */
  label: string;
  /** A second line for the tooltip and screen readers; `danger` marks the picture too, as for an organization scheduled for deletion. */
  caption?: string | undefined;
  captionTone?: "secondary" | "danger" | undefined;
  /** What opening it does, read after its name, such as "Switch or open settings". */
  "aria-label"?: string | undefined;
  /** Set over the menu's items, such as the person's name and address. */
  header?: ReactNode | undefined;
  /** Which way the menu runs beside the rail: down from the place at the top, up from the person at the foot. */
  at?: "top" | "bottom" | undefined;
  /** Shows small chevrons on the picture under the pointer and in focus, for a menu that switches between several. */
  switches?: boolean | undefined;
  /** The panel shows this one's own pages, such as the person's account. */
  active?: boolean | undefined;
  /** The menu it opens. Leave it out for a picture that opens nothing: with one organization there is nothing to switch. */
  children?: ReactNode | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const RailSwitcher = forwardRef<HTMLButtonElement, AppSidebarRailSwitcherProps>(function AppSidebarRailSwitcher(
  {
    avatar,
    label,
    caption,
    captionTone = "secondary",
    "aria-label": ariaLabel,
    header,
    at = "top",
    switches = false,
    active = false,
    children,
    className,
    "data-force": force,
  },
  ref,
) {
  const t = useUiText();
  const [open, setOpen] = useState(false);
  const purpose = useHiddenDescription(ariaLabel ?? t("sidebar.switchOrOpenSettings", "Switch or open settings"));
  const says = caption ? t("sidebar.marked", "{name}: {mark}", { name: label, mark: caption }) : label;
  if (children === undefined)
    return (
      <Tooltip content={says} side="right" sideOffset={14}>
        <span role="img" aria-label={says} className={cn("inline-flex size-36 shrink-0 items-center justify-center coarse:size-44", className)}>
          {avatar}
        </span>
      </Tooltip>
    );
  return (
    <>
      <Tooltip content={says} side="right" sideOffset={14} disabled={open}>
        <MenuButton
          ref={ref}
          side="right"
          align={at === "bottom" ? "end" : "start"}
          header={header}
          menu={children}
          onOpenChange={setOpen}
          aria-describedby={purpose.id}
          {...(active ? { "aria-current": "true" as const } : {})}
          {...(force ? { "data-force": force } : {})}
          className={cn("group/place", TILE, KAESO_APP_SIDEBAR_VARIANTS.area[active ? "active" : "default"].classes, className)}
        >
          {/* Read instead of an `aria-label`, which would hide the initials a picture may consist of from people who speak to it. */}
          <span className="sr-only">{says}</span>
          <span className="relative flex size-24 shrink-0 items-center justify-center">
            {avatar}
            {caption && captionTone === "danger" && (
              <Icon icon={icons.warning} size="xs" className="absolute -right-6 -bottom-6 rounded-pill bg-panel text-danger-text" />
            )}
            {switches && (
              <Icon
                icon={icons.unfold}
                size="xs"
                className="absolute -right-6 -bottom-6 rounded-well bg-tooltip text-fg opacity-0 shadow-xs transition-control group-hover/place:opacity-100 group-focus-visible/place:opacity-100 group-open/place:opacity-100"
              />
            )}
          </span>
        </MenuButton>
      </Tooltip>
      {purpose.node}
    </>
  );
});
RailSwitcher.displayName = "AppSidebar.RailSwitcher";

const ROW = "flex h-30 min-w-0 items-center gap-8 rounded-sidebar px-8 text-left text-body transition-control focus-ring-inset coarse:h-44";

const picker = lazyModule(() => import("./app-sidebar-picker.js"), { base: () => import.meta.url });

export interface AppSidebarOption {
  value: string;
  label: string;
  /** Its page, so a middle click or a click with the command key opens it in a tab of its own. */
  href?: string | undefined;
  leading?: ReactNode | undefined;
}

export interface AppSidebarPicker {
  /** What opening it does, read after the name, such as "Switch project". */
  label: string;
  /** Shown in its empty search field, such as "Search projects". */
  placeholder: string;
  /** What can be chosen; undefined while it loads. */
  options: AppSidebarOption[] | undefined;
  value: string;
  onValueChange: (value: string) => void;
  /** Called when it opens or closes, so the options can load only once it opens. */
  onOpenChange?: ((open: boolean) => void) | undefined;
  /** The row that closes the list, such as "All projects". */
  all?: { label: string; onSelect: () => void } | undefined;
}

export interface AppSidebarTitleProps {
  /** The area's or the place's name; empty while it loads. */
  children: string | undefined;
  /** Opens a list with a search field from the name, to switch to another place of the same kind. */
  picker?: AppSidebarPicker | undefined;
  /** At most one quiet button at the right, such as `AppSidebar.CollapseToggle`. */
  action?: ReactNode | undefined;
  className?: string | undefined;
}

const Title = forwardRef<HTMLDivElement, AppSidebarTitleProps>(function AppSidebarTitle({ children, picker: list, action, className }, ref) {
  const name = useRef<HTMLSpanElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const cut = useCut(name, true);
  const [open, setOpen] = useState(false);
  const [wanted, setWanted] = useState(false);
  const sheet = useContext(SidebarSheetContext);
  const at = useContext(AreaCtx);
  const purpose = useHiddenDescription(list?.label);
  const change = (next: boolean) => {
    setOpen(next);
    list?.onOpenChange?.(next);
  };
  const Picker = useLazyModule(picker, wanted || open, () => {
    setWanted(false);
    setOpen(false);
  })?.AppSidebarPickerPopup;
  // 1px lower, the 15px name stands on the baseline of the page's 17px title beside it.
  const text = (
    <Tooltip content={children ?? ""} side="bottom" disabled={!cut || open}>
      <span ref={name} className="relative top-1 min-w-0 truncate">
        {children}
      </span>
    </Tooltip>
  );
  const row = "flex h-32 min-w-0 items-center gap-6 px-8 text-body-lg font-medium text-fg";
  return (
    <div ref={ref} data-sidebar-head="" className={cn("app-panel-head flex shrink-0 items-center gap-8", className)}>
      <span className="flex min-w-0 flex-1">
        {list && children ? (
          <button
            ref={button}
            type="button"
            aria-haspopup="dialog"
            aria-expanded={open}
            aria-describedby={purpose.id}
            onPointerEnter={() => setWanted(true)}
            onFocus={() => setWanted(true)}
            onClick={() => change(!open)}
            className={cn(
              row,
              "group/title cursor-pointer rounded-sidebar transition-control hover:bg-fill-1 active:bg-fill-2 open:bg-fill-2 focus-ring-inset coarse:h-44",
            )}
          >
            {text}
            <Icon icon={icons.unfold} size="xs" className="shrink-0 text-fg-tertiary transition-control group-hover/title:text-fg-secondary" />
          </button>
        ) : (
          <span className={row}>{children === undefined ? <Skeleton className="h-12 w-120 rounded-pill" /> : text}</span>
        )}
      </span>
      {action && <span className="flex shrink-0 items-center">{action}</span>}
      {purpose.node}
      {list && Picker && (
        <Picker
          {...list}
          anchor={button}
          here={at.shown === at.area}
          open={open}
          onOpenChange={change}
          onPicked={() => {
            change(false);
            if (sheet && !sheet.peek) sheet.close();
          }}
        />
      )}
    </div>
  );
});
Title.displayName = "AppSidebar.Title";

const Content = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(function AppSidebarContent({ className, ...props }, ref) {
  const own = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
  useEffect(() => {
    const el = own.current;
    if (!el) return;
    const check = () => {
      el.style.setProperty("--scroll-area-overflow-y-start", `${el.scrollTop}px`);
      el.style.setProperty("--scroll-area-overflow-y-end", `${Math.max(0, el.scrollHeight - el.scrollTop - el.clientHeight)}px`);
    };
    check();
    el.addEventListener("scroll", check, { passive: true });
    let stop = observeResize([el, ...el.children], check);
    // The rows change with the area and as data loads while the scroller keeps its size.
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
    };
  }, []);
  // Browsers read touch-action only up to the nearest scroller, so this list leaves sideways drags to the phone sheet
  // around it, which closes on a swipe.
  return (
    <div
      ref={refs}
      data-sidebar-list=""
      className={cn(
        "flex min-h-0 flex-1 touch-pan-y touch-pinch-zoom flex-col gap-20 overflow-y-auto overscroll-contain px-8 pb-16 scroll-fade-y scrollbar-quiet",
        className,
      )}
      {...props}
    />
  );
});
Content.displayName = "AppSidebar.Content";

export interface AppSidebarSectionProps {
  /** The section's heading; without one its rows stand first, unnamed. */
  label?: string | undefined;
  /** Remembers whether it is folded under this id; without one the section always stays open. */
  id?: string | undefined;
  /** On the heading's line at the right, as an `AppSidebarSectionAction`. */
  action?: ReactNode | undefined;
  children: ReactNode;
  className?: string | undefined;
}

const Section = forwardRef<HTMLDivElement, AppSidebarSectionProps>(function AppSidebarSection({ label, id, action, children, className }, ref) {
  const { storageKey } = useSidebar();
  const [open, setOpen] = useStoredState(storageKey && id ? `${storageKey}:group:${id}` : undefined, true);
  const [folded, setFolded] = useState(false);
  const labelId = useId();
  const listId = useId();
  const rows = "flex flex-col gap-1";
  if (!label)
    return (
      <div ref={ref} className={className}>
        <ul className={rows}>{children}</ul>
      </div>
    );
  const heading = "flex h-30 min-w-0 items-center gap-6 px-8 text-body font-medium text-fg coarse:h-44";
  const group = { ref, role: "group", "aria-labelledby": labelId, className: cn("flex flex-col gap-2", className) };
  if (!id)
    return (
      <div {...group}>
        <div className="flex items-center justify-between">
          <span className={heading}>
            <span id={labelId} className="truncate">
              {label}
            </span>
          </span>
          {action}
        </div>
        <ul className={rows}>{children}</ul>
      </div>
    );
  return (
    <div {...group}>
      <div className="flex items-center justify-between">
        <button
          type="button"
          aria-expanded={open}
          aria-controls={open ? listId : undefined}
          onClick={() => {
            setFolded(true);
            setOpen(!open);
          }}
          className={cn(heading, "group/dt cursor-pointer rounded-sidebar transition-control focus-ring-inset")}
        >
          <span id={labelId} className="truncate">
            {label}
          </span>
          <Icon
            icon={icons.chevronRight}
            size="xs"
            className="shrink-0 collapse-turn text-fg-tertiary group-aria-expanded/dt:opacity-0 group-hover/dt:opacity-100 group-focus-visible/dt:opacity-100"
          />
        </button>
        {action}
      </div>
      {open && (
        // The rows take their height at once and fade in, but only when a person opens them, not with the page.
        <ul id={listId} className={cn(rows, folded && "collapse-motion starting:opacity-0")}>
          {children}
        </ul>
      )}
    </div>
  );
});
Section.displayName = "AppSidebar.Section";

export interface AppSidebarItemProps {
  children: ReactNode;
  icon?: IconData | undefined;
  /** What stands in the icon's place, such as a project's picture. */
  leading?: ReactNode | undefined;
  href: string;
  /** The current page. */
  active?: boolean | undefined;
  /** A quieter row that closes a list, such as "All projects"; its words stand on the names' line. */
  quiet?: boolean | undefined;
  /** The row's full name where its words alone say too little, such as "Project settings" for "Settings": read by screen readers and shown in the tooltip. */
  name?: string | undefined;
  /** What needs the person on that page, in words: a small mark at the row's end, the words in its tooltip and for screen readers. */
  mark?: string | undefined;
  /** What can be done with the row itself, as `Menu.Item`s: behind … under the pointer and behind a right click. */
  menu?: ReactNode | undefined;
  /** At the row's end, such as a badge. */
  trailing?: ReactNode | undefined;
  /** The keys that open it, shown in its tooltip when its name is cut. */
  shortcut?: string[] | string[][] | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const Item = forwardRef<HTMLAnchorElement, AppSidebarItemProps>(function AppSidebarItem(
  { children, icon, leading, href, active = false, quiet = false, name, mark, menu, trailing, shortcut, className, "data-force": force },
  ref,
) {
  const LinkComp = useLinkComponent();
  const t = useUiText();
  const label = useRef<HTMLSpanElement>(null);
  const row = useRef<HTMLLIElement>(null);
  const cut = useCut(label, true);
  const look = active ? "active" : quiet ? "quiet" : "default";
  const words = name ?? (typeof children === "string" ? children : "");
  const says = mark && t("sidebar.marked", "{name}: {mark}", { name: words, mark });
  // A page opened by its address, a key or the palette may have its row outside the list's view.
  useEffect(() => {
    const list = active && row.current?.closest<HTMLElement>("[data-sidebar-list]");
    if (!list || !row.current) return;
    const [box, own] = [list.getBoundingClientRect(), row.current.getBoundingClientRect()];
    if (own.top < box.top || own.bottom > box.bottom) list.scrollTop += own.top - box.top - (box.height - own.height) / 2;
  }, [active]);
  return (
    <li
      ref={row}
      className="relative flex"
      {...(menu
        ? {
            onContextMenu: (e: MouseEvent<HTMLElement>) => {
              e.preventDefault();
              e.currentTarget.querySelector("button")?.click();
            },
          }
        : {})}
    >
      <Tooltip content={says ?? name ?? children} side="right" disabled={!cut && !name && !mark} {...(shortcut ? { shortcut } : {})}>
        <LinkComp
          ref={ref}
          href={href}
          {...(says || name ? { "aria-label": says ?? name } : {})}
          {...(active ? { "aria-current": "page" as const } : {})}
          {...(force ? { "data-force": force } : {})}
          className={cn("group/si w-full", ROW, KAESO_APP_SIDEBAR_VARIANTS.item[look].classes, menu && "row-menu-room", className)}
        >
          <span className="flex size-16 shrink-0 items-center justify-center">
            {leading ??
              (icon && (
                <Icon
                  icon={icon}
                  size="sm"
                  filled={active}
                  className={cn("transition-control group-hover/si:text-fg", active ? "text-fg" : "text-fg-tertiary")}
                />
              ))}
          </span>
          <span ref={label} className="min-w-0 flex-1 truncate">
            {children}
          </span>
          {mark && <span aria-hidden className="mx-4 size-6 shrink-0 rounded-pill bg-warning" />}
          {trailing}
        </LinkComp>
      </Tooltip>
      {menu && (
        <MenuButton
          side="bottom"
          align="end"
          menu={menu}
          onOpenChange={noop}
          aria-label={t("sidebar.rowMenu", "More for {name}", { name: words })}
          className="row-menu absolute inset-y-0 right-0 inline-flex w-32 cursor-pointer items-center justify-center rounded-sidebar text-fg-tertiary transition-control hover:text-fg open:text-fg focus-ring-inset"
        >
          <Icon icon={icons.more} size="sm" />
        </MenuButton>
      )}
    </li>
  );
});
Item.displayName = "AppSidebar.Item";

const Note = forwardRef<HTMLLIElement, { children: ReactNode; className?: string | undefined }>(function AppSidebarNote({ children, className }, ref) {
  return (
    <li ref={ref} className={cn("flex h-30 items-center px-8 text-body text-fg-tertiary", className)}>
      <span className="truncate">{children}</span>
    </li>
  );
});
Note.displayName = "AppSidebar.Note";

const Loading = forwardRef<HTMLLIElement, { rows?: number | undefined }>(function AppSidebarLoading({ rows = 3 }, ref) {
  const t = useUiText();
  return (
    <li ref={ref}>
      <div role="status" aria-label={t("sidebar.loading", "Loading navigation")} aria-busy className="flex flex-col gap-1">
        {Array.from({ length: rows }, (_, i) => (
          <span key={i} className="flex h-30 items-center gap-8 px-8 coarse:h-44">
            <Skeleton className="size-16 rounded-avatar" />
            <Skeleton className="h-12 rounded-pill" style={{ width: `${40 + ((i * 37) % 40)}%` }} />
          </span>
        ))}
      </div>
    </li>
  );
});
Loading.displayName = "AppSidebar.Loading";

// As quiet as the headings' own buttons below it.
const CollapseToggle = forwardRef<HTMLButtonElement>(function AppSidebarCollapseToggle(_props, ref) {
  return <Toggle ref={ref} className="text-fg-tertiary" />;
});
CollapseToggle.displayName = "AppSidebar.CollapseToggle";

export const AppSidebar = Object.assign(Root, {
  Provider,
  Rail,
  RailItem,
  RailSwitcher,
  Title,
  Content,
  Section,
  Item,
  Note,
  Loading,
  CollapseToggle,
});
