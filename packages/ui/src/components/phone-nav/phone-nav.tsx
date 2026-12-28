import {
  Fragment,
  forwardRef,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type HTMLAttributes,
  type MouseEvent,
  type ReactNode,
  type Ref,
} from "react";
import { cn } from "../../utils/cn.js";
import { observeResize } from "../../utils/observe-resize.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { NewTabNote } from "../../utils/new-tab-note.js";
import { PhoneNavHead, PhoneNavLoading } from "./phone-nav-head.js";
import { SidebarSheetContext } from "../sidebar/sidebar-context.js";
import { FilterField } from "../sidebar/sidebar-filter.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_PHONE_NAV_VARIANTS = {
  shape: {
    rows: { classes: "", description: "One column of rows across the whole screen (default)" },
    tiles: { classes: "", description: "Two columns, so a long list of pages is in sight at once" },
  },
} as const;
export const KAESO_PHONE_NAV_DEFAULT_VARIANTS = { shape: "rows" } as const;

type Shape = keyof typeof KAESO_PHONE_NAV_VARIANTS.shape;
const SAY_AFTER = 500;

/** A row of a phone's menu, an app's or a site's; what is chosen there looks as beside a page. */
export const PHONE_ROW =
  "flex w-full min-w-0 cursor-pointer items-center gap-8 rounded-sidebar px-8 text-start text-touch transition-control hover:bg-fill-1 active:bg-fill-2 focus-ring-inset";
export const PHONE_ROW_CHOSEN = "bg-fill-2 text-fg hover:bg-fill-3 active:bg-fill-3";

export interface PhoneNavProps extends HTMLAttributes<HTMLElement> {
  /** Where one is: a `PhoneNav.Place`, beside the button that closes the menu where the one that opened it stands. */
  place: ReactNode;
  /** Under it: a `PhoneNav.Search`. */
  search?: ReactNode | undefined;
  /** At the foot, in the thumb's reach: the `PhoneNav.Area`s. */
  areas?: ReactNode | undefined;
  /** Names what the list shows, such as the area: another one is built anew and starts at its own top. */
  shows?: string | undefined;
  /** What the search found, in words, for screen readers: said once typing rests. */
  said?: string | undefined;
  "aria-label": string;
  /** The pages, as `PhoneNav.Group`s. */
  children: ReactNode;
}

const Root = forwardRef<HTMLElement, PhoneNavProps>(function PhoneNav({ place, search, areas, shows, said = "", children, className, ...props }, ref) {
  const sheet = useContext(SidebarSheetContext);
  const list = useRef<HTMLDivElement>(null);
  // Another area starts at its top, or at the page one is on where that lies further down.
  useLayoutEffect(() => {
    const el = list.current;
    if (!el) return;
    const row = el.querySelector<HTMLElement>("[aria-current=page]");
    el.scrollTop = row && row.offsetTop + row.offsetHeight > el.clientHeight ? row.offsetTop - el.clientHeight / 2 : 0;
  }, [shows, sheet?.open]);
  const [heard, setHeard] = useState("");
  useEffect(() => {
    const timer = setTimeout(() => setHeard(said), said ? SAY_AFTER : 0);
    return () => clearTimeout(timer);
  }, [said]);
  const row = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = row.current;
    if (!el) return;
    const words = [...el.querySelectorAll<HTMLElement>(".phone-area-name")];
    const measure = () =>
      el.toggleAttribute(
        "data-pictures-only",
        words.some((w) => w.scrollWidth > w.clientWidth + 1),
      );
    measure();
    return observeResize([el, ...words], measure);
  }, [areas]);
  return (
    <nav
      ref={ref}
      data-phone-nav=""
      // Older apps for Mac leave this the room of their window's buttons.
      data-sidebar-root=""
      className={cn("flex h-full w-full flex-col bg-panel text-fg", className)}
      {...props}
    >
      <PhoneNavHead>{place}</PhoneNavHead>
      {search && <div className="shrink-0 px-16 pt-4 pb-8">{search}</div>}
      {/* Here before its text, or a screen reader says nothing. */}
      <div role="status" className="sr-only">
        {heard}
      </div>
      <div
        ref={list}
        data-phone-nav-list=""
        className="relative min-h-0 flex-1 touch-pan-y touch-pinch-zoom overflow-y-auto overscroll-contain pb-16 scroll-fade-y scrollbar-quiet"
      >
        <Fragment key={shows}>{children}</Fragment>
      </div>
      {areas && (
        <div ref={row} data-phone-nav-areas="" className="flex h-52 shrink-0 items-stretch px-8 hairline-t-strong">
          {areas}
        </div>
      )}
    </nav>
  );
});
Root.displayName = "PhoneNav";

export interface PhoneNavPlaceProps {
  avatar: ReactNode;
  children: ReactNode;
  /** Shows the other places instead of the pages, and the pages again. Leave it out where there is nowhere else to go. */
  onClick?: (() => void) | undefined;
  /** The other places are shown. */
  open?: boolean | undefined;
  /** What pressing it does, read after the name. */
  description?: string | undefined;
}

export const Place = forwardRef<HTMLElement, PhoneNavPlaceProps>(function PhoneNavPlace({ avatar, children, onClick, open = false, description }, ref) {
  const inner = (
    <>
      {avatar}
      {/* A last letter such as "r" leans past its own width, where the clipping would shave it. */}
      <span className="-me-2 min-w-0 truncate pe-2 text-touch font-semibold">{children}</span>
    </>
  );
  const box = "flex h-44 min-w-0 items-center gap-10 rounded-sidebar px-8 text-start";
  if (!onClick)
    return (
      <span ref={ref} className={box}>
        {inner}
      </span>
    );
  return (
    <button
      ref={ref as Ref<HTMLButtonElement>}
      type="button"
      onClick={onClick}
      aria-expanded={open}
      {...(description ? { "aria-description": description } : {})}
      className={cn(box, "cursor-pointer transition-control active:bg-fill-2 focus-ring-inset")}
    >
      {inner}
      <Icon icon={open ? icons.chevronUp : icons.unfold} size="xs" className="-ms-4 shrink-0 text-fg-tertiary" />
    </button>
  );
});
Place.displayName = "PhoneNav.Place";

export interface PhoneNavSearchProps {
  /** What it finds, read by screen readers and shown while it is empty. */
  label: string;
  value: string;
  onValueChange: (value: string) => void;
  /** Enter opens the first thing found. */
  onSubmit?: (() => void) | undefined;
  onFocus?: (() => void) | undefined;
  onBlur?: (() => void) | undefined;
}

export const Search = forwardRef<HTMLInputElement, PhoneNavSearchProps>(function PhoneNavSearch({ onValueChange, onSubmit, ...props }, ref) {
  return (
    <FilterField
      ref={ref}
      phone
      enterKeyHint="go"
      autoCapitalize="off"
      onChange={(e) => onValueChange(e.target.value)}
      // Escape empties the field first, then closes the menu.
      onClear={() => onValueChange("")}
      onKeyDown={(e) => e.key === "Enter" && onSubmit?.()}
      {...props}
    />
  );
});
Search.displayName = "PhoneNav.Search";

export interface PhoneNavGroupProps {
  /** Written over its pages. */
  label?: string | undefined;
  /** At the end of the label's line: one quiet button for what concerns them all, such as another organization's. */
  action?: ReactNode | undefined;
  /** `tiles` puts pages of short names in two columns, `rows` for places and whatever people named themselves. */
  shape?: Shape | undefined;
  children: ReactNode;
}

export const Group = forwardRef<HTMLDivElement, PhoneNavGroupProps>(function PhoneNavGroup({ label, action, shape = "rows", children }, ref) {
  const id = useId();
  return (
    <div ref={ref} role="group" {...(label ? { "aria-labelledby": id } : {})} className="phone-nav-group">
      {label && (
        <div data-line-end="" className="flex h-32 items-center justify-between gap-8 px-16 text-body font-medium">
          <span id={id} className="min-w-0 truncate">
            {label}
          </span>
          {action}
        </div>
      )}
      <ul role="list" className={cn("px-8", shape === "tiles" && "grid grid-cols-2")}>
        {children}
      </ul>
    </div>
  );
});
Group.displayName = "PhoneNav.Group";

export interface PhoneNavItemProps {
  children: string;
  icon?: IconData | undefined;
  /** In place of an icon: a project's or an organization's picture, 20px. */
  leading?: ReactNode | undefined;
  href?: string | undefined;
  external?: boolean | undefined;
  onClick?: (() => void) | undefined;
  /** What it does happens in the menu, which stays open. */
  stays?: boolean | undefined;
  /** Follows a plain press of the link itself, such as another project on the same page; a press with a key stays the browser's. */
  onSelect?: (() => void) | undefined;
  /** The page or place one is on. */
  active?: boolean | undefined;
  /** What it is, quietly at the row's end, for something found among others. */
  hint?: string | undefined;
  /** What needs the person there, read after the name: a small mark at the row's end. */
  mark?: string | undefined;
  /** Quieter than the rows above it, such as the way to all of them. */
  quiet?: boolean | undefined;
}

const newTab = (t: ReturnType<typeof useUiText>) => t("link.opensInNewTab", " (opens in a new tab)");

export const Item = forwardRef<HTMLElement, PhoneNavItemProps>(function PhoneNavItem(
  { children, icon, leading, href, external, onClick, stays = false, onSelect, active = false, hint, mark, quiet = false },
  ref,
) {
  const LinkComp = useLinkComponent();
  const t = useUiText();
  const inner = (
    <>
      <span className="flex size-20 shrink-0 items-center justify-center">
        {leading ?? (icon && <Icon icon={icon} size="lg" filled={active} className={active ? "text-fg" : "text-fg-secondary"} />)}
      </span>
      <span className="phone-row-name">{children}</span>
      {hint && <span className="min-w-0 flex-1 truncate pe-4 text-end text-small text-fg-secondary">{hint}</span>}
      {mark && <span aria-hidden className="ms-auto me-4 size-6 shrink-0 rounded-pill bg-warning forced-line" />}
      {external && <NewTabNote />}
    </>
  );
  const common = {
    ...(active ? { "aria-current": "page" as const } : {}),
    ...(mark ? { "aria-label": t("sidebar.marked", "{name}: {mark}", { name: children, mark }) + (external ? newTab(t) : "") } : {}),
    // 4px at its end, and every German name of the console's fits a phone of 390.
    className: cn(PHONE_ROW, "h-44 pe-4", quiet && "text-fg-secondary", active && PHONE_ROW_CHOSEN),
  };
  return (
    <li data-phone-nav-row="" className="min-w-0">
      {href && external ? (
        <a ref={ref as Ref<HTMLAnchorElement>} href={href} target="_blank" rel="noopener noreferrer" {...common}>
          {inner}
        </a>
      ) : href ? (
        <LinkComp
          ref={ref as Ref<HTMLAnchorElement>}
          href={href}
          {...common}
          {...(onSelect
            ? {
                onClick: (e: MouseEvent<HTMLElement>) => {
                  if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
                  e.preventDefault();
                  onSelect();
                },
              }
            : {})}
        >
          {inner}
        </LinkComp>
      ) : (
        <button ref={ref as Ref<HTMLButtonElement>} type="button" {...(stays ? {} : { "data-leaves-navigation": "" })} onClick={onClick} {...common}>
          {inner}
        </button>
      )}
    </li>
  );
});
Item.displayName = "PhoneNav.Item";

export interface PhoneNavAreaProps {
  /** One short word under the picture. */
  label: string;
  icon?: IconData | undefined;
  /** In place of an icon: the person's picture, 20px. */
  avatar?: ReactNode | undefined;
  href?: string | undefined;
  onClick?: (() => void) | undefined;
  /** The menu shows this area's pages. */
  active?: boolean | undefined;
  mark?: string | undefined;
}

export const Area = forwardRef<HTMLElement, PhoneNavAreaProps>(function PhoneNavArea({ label, icon, avatar, href, onClick, active = false, mark }, ref) {
  const t = useUiText();
  const className = cn(
    "relative flex min-w-0 flex-auto cursor-pointer flex-col items-center justify-center gap-2 rounded-sidebar focus-ring-inset",
    active ? "text-fg" : "text-fg-secondary hover:text-fg active:text-fg",
  );
  // The word under the picture may leave, so what is read stands beside it.
  const name = (mark ? t("sidebar.marked", "{name}: {mark}", { name: label, mark }) : label) + (href ? newTab(t) : "");
  const inner = (
    <>
      <span className="relative flex size-20 items-center justify-center">
        {avatar ?? (icon && <Icon icon={icon} size="lg" filled={active} />)}
        {mark && <span aria-hidden className="absolute -top-2 -end-2 size-6 rounded-pill bg-info forced-line" />}
      </span>
      <span aria-hidden className="phone-area-name text-caption">
        {label}
      </span>
      <span className="sr-only">{name}</span>
    </>
  );
  return href ? (
    <a ref={ref as Ref<HTMLAnchorElement>} href={href} target="_blank" rel="noopener noreferrer" className={className}>
      {inner}
    </a>
  ) : (
    <button ref={ref as Ref<HTMLButtonElement>} type="button" onClick={onClick} aria-pressed={active} className={className}>
      {inner}
    </button>
  );
});
Area.displayName = "PhoneNav.Area";

/** Stands in place of pages: there are none, or nothing was found. Give a search's to `said` too. */
const Note = forwardRef<HTMLParagraphElement, { children: ReactNode }>(function PhoneNavNote({ children }, ref) {
  return (
    <p ref={ref} className="px-16 py-12 text-touch text-fg-secondary">
      {children}
    </p>
  );
});
Note.displayName = "PhoneNav.Note";

/** Holds the room of rows that load, so nothing under them moves. */
const Loading = forwardRef<HTMLLIElement, { rows?: number | undefined }>(function PhoneNavRowsLoading({ rows = 3 }, ref) {
  return <PhoneNavLoading ref={ref} rows={rows} />;
});
Loading.displayName = "PhoneNav.Loading";

export const PhoneNav = Object.assign(Root, { Place, Search, Group, Item, Area, Note, Loading });
