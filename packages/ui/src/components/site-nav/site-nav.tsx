import {
  forwardRef,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type HTMLAttributes,
  type MouseEvent,
  type ReactNode,
} from "react";
import { cn } from "../../utils/cn.js";
import { NewTabNote, useLinkComponent } from "../../utils/link-provider.js";
import { observeResize } from "../../utils/observe-resize.js";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { SiteNavHead } from "../phone-nav/phone-nav-head.js";
import { PhoneNav } from "../phone-nav/phone-nav.js";
import { useNavigationSheet } from "../sidebar/sidebar-context.js";

export const KAESO_SITE_NAV_VARIANTS = {
  pages: {
    names: {
      classes: "grid grid-cols-2 data-four:grid-cols-4 data-one:grid-cols-1",
      description: "Two columns, for names of a word or two, or four where the menu is wide; one where a family has a name too long for that (default)",
    },
    titles: { classes: "flex flex-col", description: "One column, for titles that are whole phrases; a long one takes a second line" },
  },
} as const;
export const KAESO_SITE_NAV_DEFAULT_VARIANTS = { pages: "names" } as const;

type Pages = keyof typeof KAESO_SITE_NAV_VARIANTS.pages;

export interface SiteNavPage {
  /** What stays the same in every language, such as its address without one. */
  id: string;
  title: string;
  href: string;
  external?: boolean | undefined;
  /** How far it is set in, under the page it belongs to. */
  depth?: number | undefined;
  /** At the row's end, such as a count. */
  trailing?: ReactNode | undefined;
  /** Only shown where the search finds it. */
  tucked?: boolean | undefined;
  /** What else the search finds it by. */
  words?: readonly string[] | undefined;
}

export interface SiteNavFamily {
  id: string;
  title?: string | undefined;
  pages: readonly SiteNavPage[];
}

export interface SiteNavProps extends Omit<HTMLAttributes<HTMLElement>, "children"> {
  "aria-label": string;
  families: readonly SiteNavFamily[];
  current: string;
  search: string;
  pages?: Pages | undefined;
  foot?: ReactNode | undefined;
  brandHref?: string | undefined;
  brandLabel?: string | undefined;
  storageKey?: string | undefined;
}

interface Kept {
  current: string;
  open: string[];
  top: number;
}

function read(key: string | undefined): Kept | undefined {
  try {
    return key ? ((JSON.parse(sessionStorage.getItem(key) ?? "null") as Kept | null) ?? undefined) : undefined;
  } catch {
    return undefined;
  }
}

const plain = (text: string) =>
  text
    .normalize("NFD")
    .replace(/[\p{M}\s\p{Pd}]/gu, "")
    .toLowerCase();

/** How well a page answers: by its whole name, by how that begins, by a part of it, by another word for it; or not. */
function rank({ title, words = [] }: SiteNavPage, wanted: string): number {
  const name = plain(title);
  if (name.includes(wanted)) return name === wanted ? 0 : name.startsWith(wanted) ? 1 : 2;
  const begins = (text: string) => text.split(" ").some((_, i, all) => plain(all.slice(i).join("")).startsWith(wanted));
  return words.some(begins) ? 3 : Infinity;
}

/** What is found, the best first: in its family, and the families by their best. */
function find(families: readonly SiteNavFamily[], wanted: string): SiteNavFamily[] {
  const best = (f: SiteNavFamily) => rank(f.pages[0]!, wanted);
  return families
    .map((f) => ({
      ...f,
      pages: f.pages.filter((p) => rank(p, wanted) < Infinity).sort((a, b) => rank(a, wanted) - rank(b, wanted)),
    }))
    .filter((f) => f.pages.length)
    .sort((a, b) => best(a) - best(b));
}

const familyOf = (families: readonly SiteNavFamily[], page: string) => families.find((f) => f.title && f.pages.some((p) => p.id === page))?.id;

export const SiteNav = forwardRef<HTMLElement, SiteNavProps>(function SiteNav(
  { families, current, search, pages = KAESO_SITE_NAV_DEFAULT_VARIANTS.pages, foot, brandHref, brandLabel, storageKey, className, ...props },
  ref,
) {
  const t = useUiText();
  const sheet = useNavigationSheet();
  const key = storageKey && `kaeso:${storageKey}:menu`;
  const home = familyOf(families, current);
  const [kept] = useState(() => read(key));
  const [open, setOpen] = useState<string[]>(() => (kept?.current === current ? kept.open : home ? [home] : []));
  // A page chosen here leaves the families as they are; every other way to one shows its own family alone.
  const [pressed, setPressed] = useState<string>();
  const [shown, setShown] = useState(current);
  if (shown !== current) {
    setShown(current);
    setPressed(undefined);
    const own = home ? [home] : [];
    setOpen(pressed === current ? [...new Set([...open, ...own])] : own);
  }
  const [query, setQuery] = useState("");
  const wanted = plain(query);

  const list = useRef<HTMLDivElement>(null);
  const top = useRef(kept?.current === current ? kept.top : 0);
  const searching = useRef(false);
  const save = useCallback(() => {
    if (!key) return;
    try {
      sessionStorage.setItem(key, JSON.stringify({ current, open, top: top.current } satisfies Kept));
    } catch {}
  }, [key, current, open]);
  useEffect(() => {
    save();
    window.addEventListener("pagehide", save);
    return () => {
      save();
      window.removeEventListener("pagehide", save);
    };
  }, [save, sheet.open]);
  // It opens where it was left, with the current page in sight.
  useLayoutEffect(() => {
    if (!sheet.open) return setQuery("");
    const el = list.current;
    if (!el) return;
    el.scrollTop = top.current;
    const row = el.querySelector('[aria-current="page"]')?.getBoundingClientRect();
    const box = el.getBoundingClientRect();
    if (row && (row.top < box.top || row.bottom > box.bottom)) el.scrollTop += row.top - box.top - (box.height - row.height) / 2;
  }, [sheet.open]);
  // Another way than its rows, such as going back, led to another page: the menu makes way for it.
  const closes = useRef(sheet);
  useLayoutEffect(() => {
    closes.current = sheet;
  });
  const seen = useRef(current);
  useEffect(() => {
    if (seen.current === current) return;
    seen.current = current;
    if (closes.current.open) closes.current.close();
  }, [current]);
  // What is found starts at the top; without a search the list stands where it was before.
  useLayoutEffect(() => {
    searching.current = !!wanted;
    if (list.current) list.current.scrollTop = wanted ? 0 : top.current;
  }, [wanted]);

  const found = useMemo(() => (wanted ? find(families, wanted) : undefined), [families, wanted]);
  const count = found?.reduce((n, f) => n + f.pages.length, 0) ?? 0;
  const nothing = t("siteNav.nothing", "No page by that name");
  // Said once typing rests.
  const says = found ? (count ? t("commandList.results", "{count, plural, one {# result} other {# results}}", { count }) : nothing) : "";
  const [said, setSaid] = useState("");
  useEffect(() => {
    const timer = setTimeout(() => setSaid(says), says ? SAY_AFTER : 0);
    return () => clearTimeout(timer);
  }, [says]);
  const toggle = (id: string) => setOpen((o) => (o.includes(id) ? o.filter((x) => x !== id) : [...o, id]));
  const rows = (family: SiteNavFamily, quiet: boolean) => (
    <PageList pages={pages} items={family.pages} current={current} quiet={quiet} flat={!!found} onPress={setPressed} />
  );
  return (
    <nav ref={ref} data-phone-nav="" data-site-nav="" className={cn("flex h-full w-full flex-col bg-panel text-fg", className)} {...props}>
      <SiteNavHead href={brandHref} label={brandLabel} />
      <div className="shrink-0 px-gutter pt-4 pb-8">
        <PhoneNav.Search
          label={search}
          value={query}
          onValueChange={setQuery}
          onSubmit={() => wanted && list.current?.querySelector<HTMLElement>("a[href]")?.click()}
        />
      </div>
      <div role="status" className="sr-only">
        {said}
      </div>
      <div
        ref={list}
        data-site-nav-list=""
        onScroll={(e) => {
          if (!searching.current && e.currentTarget.clientHeight) top.current = e.currentTarget.scrollTop;
        }}
        className="relative min-h-0 flex-1 touch-pan-y touch-pinch-zoom overflow-y-auto overscroll-contain px-8 pb-16 sm:px-16 scroll-fade-y scrollbar-quiet"
      >
        {found && !count && (
          <p aria-hidden className="px-8 py-8 text-touch text-fg-tertiary">
            {nothing}
          </p>
        )}
        {(found ?? families).map((family, i) =>
          !family.title ? (
            <div key={family.id} className={found ? cn(i > 0 && "pt-16") : "pb-8"}>
              {rows(family, false)}
            </div>
          ) : found ? (
            <section key={family.id} aria-label={family.title} className={i ? "pt-16" : undefined}>
              <div aria-hidden className="px-8 pb-4 text-body text-fg-secondary">
                {family.title}
              </div>
              {rows(family, false)}
            </section>
          ) : (
            <Family key={family.id} title={family.title} here={family.id === home} open={open.includes(family.id)} onToggle={() => toggle(family.id)}>
              {rows(family, true)}
            </Family>
          ),
        )}
      </div>
      {foot && (
        <div data-phone-nav-areas="" data-line-end="" className="flex h-52 shrink-0 items-center justify-between gap-8 px-gutter hairline-t-strong">
          {foot}
        </div>
      )}
    </nav>
  );
});
SiteNav.displayName = "SiteNav";

/** From this width of its own the list has room for four columns of names. */
const FOUR_FROM = 600;
const SAY_AFTER = 500;

const ROW =
  "flex min-h-40 w-full min-w-0 cursor-pointer items-center gap-8 rounded-menu px-8 py-8 text-left text-touch transition-control active:bg-fill-2 focus-ring-inset";

function Family({ title, here, open, onToggle, children }: { title: string; here: boolean; open: boolean; onToggle: () => void; children: ReactNode }) {
  return (
    <div role="group" aria-label={title} className={open ? "pb-8" : undefined}>
      <button type="button" aria-expanded={open} onClick={onToggle} className={cn(ROW, "justify-between", here && "font-medium")}>
        {title}
        <Icon icon={open ? icons.chevronDown : icons.chevronRight} size="xs" className="shrink-0 text-fg-tertiary" />
      </button>
      {open && children}
    </div>
  );
}

interface PageListProps {
  pages: Pages;
  items: readonly SiteNavPage[];
  current: string;
  quiet: boolean;
  flat: boolean;
  onPress: (id: string) => void;
}

function PageList({ pages, items, current, quiet, flat, onPress }: PageListProps) {
  const LinkComp = useLinkComponent();
  const list = useRef<HTMLUListElement>(null);
  // Every name is shown whole: where one needs more than its column, the family stands in one.
  useLayoutEffect(() => {
    const el = list.current;
    if (!el || pages === "titles") return;
    const names = [...el.querySelectorAll("[data-name]")];
    const whole = (columns: "data-four" | "data-two" | "data-one") => {
      for (const other of ["data-four", "data-two", "data-one"]) el.toggleAttribute(other, other === columns);
      return names.every((name) => name.scrollWidth <= name.clientWidth);
    };
    const fit = () => void ((el.clientWidth >= FOUR_FROM && whole("data-four")) || whole("data-two") || whole("data-one"));
    fit();
    return observeResize([el], fit);
    // The current page's name is drawn wider than the others.
  }, [pages, items, current]);
  return (
    <ul ref={list} role="list" className={cn("group/pages", KAESO_SITE_NAV_VARIANTS.pages[pages].classes)}>
      {items.map((page) => {
        if (page.tucked && !flat) return null;
        const active = page.id === current;
        const inner = (
          <>
            <span data-name="" className={cn("min-w-0", pages === "names" && "overflow-hidden whitespace-nowrap")}>
              {page.title}
            </span>
            {(page.trailing !== undefined || page.external) && (
              <span className="flex shrink-0 items-center gap-6 text-fg-tertiary">
                {page.trailing}
                {page.external && <Icon icon={icons.externalLink} size="xs" />}
              </span>
            )}
            {page.external && <NewTabNote />}
          </>
        );
        const common = {
          href: page.href,
          ...(active ? { "aria-current": "page" as const } : {}),
          className: cn(ROW, active ? "bg-fill-2 font-medium" : quiet && "text-fg-secondary"),
        };
        return (
          <li key={page.id} className="min-w-0" {...(page.depth && !flat ? { style: { paddingInlineStart: page.depth * 16 } satisfies CSSProperties } : {})}>
            {page.external ? (
              <a target="_blank" rel="noopener noreferrer" {...common}>
                {inner}
              </a>
            ) : (
              <LinkComp
                {...common}
                onClick={(e: MouseEvent<HTMLElement>) => {
                  if (!(e.metaKey || e.ctrlKey || e.shiftKey || e.altKey)) onPress(page.id);
                }}
              >
                {inner}
              </LinkComp>
            )}
          </li>
        );
      })}
    </ul>
  );
}
