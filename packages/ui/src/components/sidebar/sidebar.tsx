import type * as React from "react";
import {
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
  type ReactNode,
  type Ref,
} from "react";
import { Collapsible } from "@base-ui/react/collapsible";
import { DISCLOSURE_TRIGGER, DisclosureChevron } from "../collapsible/disclosure.js";
import { cn } from "../../utils/cn.js";
import { RaisedContent } from "../../utils/inset.js";
import { observeResize } from "../../utils/observe-resize.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { showsText, useHiddenDescription } from "../../utils/hidden-description.js";
import { useStoredState } from "../../hooks/use-stored-state.js";
import { SidebarFloatingContext, SidebarSheetContext } from "./sidebar-context.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Kbd } from "../kbd/kbd.js";
import { icons } from "../../icons/vocabulary.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useUiText } from "../../i18n/context.js";
import { BrandWordmark, LazyMenu, Provider, SlideCtx, useCut, useLayout, useSidebar } from "./sidebar-state.js";
import { BackLink, KAESO_SIDEBAR_VARIANTS, Switcher } from "./sidebar-parts.js";
import { ResizeEdge } from "./sidebar-edge.js";
import { reducedMotion, slideColumn } from "./sidebar-slide.js";
import { CollapseToggle } from "./sidebar-toggle.js";
import { FilterField } from "./sidebar-filter.js";

export interface SidebarProps extends HTMLAttributes<HTMLElement> {
  resizable?: boolean | undefined;
  "aria-label"?: string | undefined;
}

const Root = forwardRef<HTMLElement, SidebarProps>(function Sidebar({ resizable = true, className, children, style, "aria-label": ariaLabel, ...props }, ref) {
  const { rail, width, collapsed } = useSidebar();
  const slide = useContext(SlideCtx);
  const t = useUiText();
  const column = useRef<HTMLDivElement | null>(null);
  const panel = useRef<HTMLDivElement | null>(null);
  const navEl = useRef<HTMLElement | null>(null);
  const navRef = useMemo(() => mergeRefs(navEl, ref), [ref]);
  const follow = useCallback((w: number) => {
    if (column.current) column.current.style.width = `${w}px`;
    if (panel.current) panel.current.style.width = `${w}px`;
    navEl.current?.style.setProperty("--k-sidebar-width", `${w}px`);
  }, []);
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
        floating ? "bg-panel" : "bg-panel beside:bg-chrome",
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
      {resizable && !rail && !hidden && <ResizeEdge follow={follow} />}
    </div>
  );
});
Root.displayName = "Sidebar";

// The line shows where rows go under, so it belongs to whichever band touches the list (Sidebar.Content marks it):
// drawn by the head, it would run along the top of a search that stands under the switcher.
const EDGE_ABOVE_LIST = "transition-control data-rows-under:hairline-b-strong";
const EDGE_BELOW_LIST = "transition-control data-rows-under:hairline-t-strong";

const Header = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(function SidebarHeader({ className, ...props }, ref) {
  return <div ref={ref} className={cn("mt-8 flex h-52 shrink-0 items-center gap-4 px-8", EDGE_ABOVE_LIST, className)} {...props} />;
});
Header.displayName = "Sidebar.Header";

export interface SidebarBrandProps {
  /** What stands in the wordmark's place, such as the switcher of the place the app is in. */
  lead?: ReactNode | undefined;
  href?: string | undefined;
  label?: string | undefined;
  /** Without a lead, the wordmark stands first (default); `false` leaves the row to its children, at its end. */
  wordmark?: boolean | undefined;
  children?: ReactNode | undefined;
  className?: string | undefined;
}

const Brand = forwardRef<HTMLDivElement, SidebarBrandProps>(function SidebarBrand({ lead, href, label = "Kaeso", wordmark = true, children, className }, ref) {
  const { rail } = useLayout();
  if (lead) {
    return (
      <Header ref={ref} className={cn(rail ? (children ? "h-auto min-h-52 flex-col justify-center py-6" : "justify-center") : "gap-4 px-12", className)}>
        <span className={cn("flex min-w-0", !rail && "flex-1")}>{lead}</span>
        {children && <span className="flex shrink-0 items-center">{children}</span>}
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
    <Header ref={ref} className={cn(wordmark ? "justify-between" : "justify-end", "pr-16 pl-28", className)}>
      {wordmark && <BrandWordmark href={href} label={label} />}
      {children && <span className="flex items-center">{children}</span>}
    </Header>
  );
});
Brand.displayName = "Sidebar.Brand";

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
    "group/place flex h-36 w-full min-w-0 items-center gap-8 rounded-sidebar px-16 text-left text-body font-medium text-fg",
    (children || href) && "cursor-pointer transition-control hover:bg-fill-2 active:bg-fill-3 open:bg-fill-3 focus-ring-inset coarse:h-44",
    rail && "justify-center px-0",
    className,
  );
  const inner = (
    <>
      <span className="flex size-18 shrink-0 items-center justify-center">{avatar}</span>
      {rail ? <span className="sr-only">{label}</span> : <PlaceName label={label} />}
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

function PlaceName({ label }: { label: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const cut = useCut(ref, true);
  return (
    <Tooltip content={label} side="right" disabled={!cut}>
      <span ref={ref} className="min-w-0 flex-1 truncate">
        {label}
      </span>
    </Tooltip>
  );
}

const Content = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(function SidebarContent({ className, ...props }, ref) {
  const { rail } = useLayout();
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
  // phone sheet around it, which closes on a swipe.
  return (
    <div
      ref={refs}
      className={cn(
        "flex min-h-0 flex-1 touch-pan-y touch-pinch-zoom flex-col gap-12 overflow-y-auto overscroll-contain pt-8 pb-16 scrollbar-quiet",
        rail ? "px-8" : "px-12",
        className,
      )}
      {...props}
    />
  );
});
Content.displayName = "Sidebar.Content";

const Footer = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(function SidebarFooter({ className, ...props }, ref) {
  const { rail } = useLayout();
  return (
    <RaisedContent>
      <div
        ref={ref}
        className={cn(
          "mb-8 flex min-h-52 shrink-0 items-center gap-8 py-8 sidebar-foot",
          EDGE_BELOW_LIST,
          rail ? "flex-col-reverse justify-center gap-4 px-8" : "px-12",
          className,
        )}
        {...props}
      />
    </RaisedContent>
  );
});
Footer.displayName = "Sidebar.Footer";

export interface SidebarGroupProps {
  label?: ReactNode | undefined;
  id?: string | undefined;
  defaultOpen?: boolean | undefined;
  collapsible?: boolean | undefined;
  current?: boolean | undefined;
  children: ReactNode;
  className?: string | undefined;
}

const Group = forwardRef<HTMLDivElement, SidebarGroupProps>(function SidebarGroup(
  { label, id, defaultOpen = true, collapsible = true, current = false, children, className },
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
          <div id={labelId} className="flex h-32 items-center px-16 text-caption font-medium text-fg-tertiary">
            {label}
          </div>
        )}
        <ul className="flex flex-col gap-1">{children}</ul>
      </div>
    );
  }
  return (
    <Collapsible.Root ref={ref} open={open} onOpenChange={(o: boolean) => setOpen(o)} className={cn("flex flex-col", className)}>
      <Collapsible.Trigger
        className={cn(
          DISCLOSURE_TRIGGER,
          "h-32 rounded-sidebar px-16 text-caption font-medium text-fg-tertiary hover:bg-fill-2 hover:text-fg active:bg-fill-3 coarse:h-36",
        )}
      >
        <span className="min-w-0 flex-1 truncate">{label}</span>
        <DisclosureChevron />
      </Collapsible.Trigger>
      <Collapsible.Panel className="collapse-motion">
        <ul className="flex flex-col gap-1 pt-2">{children}</ul>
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
  onClick?: ((e: MouseEvent<HTMLElement>) => void) | undefined;
  active?: boolean | undefined;
  count?: number | undefined;
  trailing?: ReactNode | undefined;
  depth?: 0 | 1 | 2 | undefined;
  shortcut?: string[] | string[][] | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const DEPTH = ["", "pl-40", "pl-64"] as const;

const Item = forwardRef<HTMLElement, SidebarItemProps>(function SidebarItem(
  { children, icon, leading, href, onClick, active, count, trailing, depth = 0, shortcut, className, "data-force": force },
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
    "group/si flex h-32 w-full min-w-0 cursor-pointer items-center gap-10 rounded-sidebar px-16 text-left text-small font-medium transition-control focus-ring-inset coarse:h-36",
    active ? KAESO_SIDEBAR_VARIANTS.item.active.classes : KAESO_SIDEBAR_VARIANTS.item.default.classes,
    !rail && DEPTH[depth],
    rail && "justify-center px-0",
    className,
  );
  const inner = (
    <>
      {leading ? (
        <span className="flex size-16 shrink-0 items-center justify-center">{leading}</span>
      ) : (
        icon && (
          <Icon icon={icon} size="sm" filled={active} className={cn("text-fg-secondary transition-control group-hover/si:text-fg", active && "text-fg")} />
        )
      )}
      {rail ? (
        <span className="sr-only">{children}</span>
      ) : (
        <span ref={label} className="min-w-0 flex-1 truncate">
          {children}
        </span>
      )}
      {!rail && count !== undefined && <span className={cn("text-caption font-medium tabular", active ? "text-fg" : "text-fg-tertiary")}>{count}</span>}
      {!rail && trailing}
    </>
  );
  const common = {
    className: classes,
    ...(active ? { "aria-current": "page" as const } : {}),
    ...(force ? { "data-force": force } : {}),
  };
  const el = href ? (
    <LinkComp ref={ref as React.Ref<HTMLAnchorElement>} href={href} {...common} {...(onClick ? { onClick } : {})}>
      {inner}
    </LinkComp>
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

const Loading = forwardRef<HTMLDivElement, { rows?: number | undefined }>(function SidebarLoading({ rows = 5 }, ref) {
  const t = useUiText();
  return (
    <div ref={ref} role="status" aria-label={t("sidebar.loading", "Loading navigation")} aria-busy className="flex flex-col gap-1">
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="flex h-32 items-center gap-10 px-16 coarse:h-36">
          <Skeleton className="size-16 rounded-pill" />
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
  className?: string | undefined;
};

const Action = forwardRef<HTMLButtonElement, SidebarActionProps>(function SidebarAction({ icon, label, shortcut, onClick, className }, ref) {
  const { rail } = useLayout();
  const sheet = useContext(SidebarSheetContext);
  const activate = () => {
    onClick?.();
    if (sheet && !sheet.peek) sheet.close();
  };
  return (
    <Tooltip content={label} {...(shortcut ? { shortcut } : {})} {...(rail ? { side: "right" as const } : {})}>
      <button
        ref={ref}
        type="button"
        aria-label={label}
        onClick={activate}
        className={cn(
          "relative inline-flex size-32 shrink-0 cursor-pointer items-center justify-center rounded-sidebar text-fg-secondary transition-control tap-target hover:bg-fill-2 hover:text-fg active:bg-fill-3 focus-ring",
          className,
        )}
      >
        <Icon icon={icon} size="sm" />
      </button>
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
    <div className={cn("shrink-0 px-12 pb-8", EDGE_ABOVE_LIST)}>
      <button
        ref={ref}
        type="button"
        onClick={() => {
          onClick?.();
          if (sheet && !sheet.peek) sheet.close();
        }}
        className={cn(
          "flex h-32 w-full min-w-0 cursor-pointer items-center gap-10 rounded-sidebar pr-8 pl-16 text-left text-small font-medium bg-fill-1 shadow-ring text-fg-secondary transition-control hover:bg-fill-2 hover:text-fg active:bg-fill-3 focus-ring-inset coarse:h-44",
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

const Filter = forwardRef<HTMLInputElement, SidebarFilterProps>(function SidebarFilter(props, ref) {
  const { rail } = useLayout();
  if (rail) return null;
  return (
    <div className={cn("shrink-0 px-12 pb-8", EDGE_ABOVE_LIST)}>
      <FilterField ref={ref} {...props} />
    </div>
  );
});
Filter.displayName = "Sidebar.Filter";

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
