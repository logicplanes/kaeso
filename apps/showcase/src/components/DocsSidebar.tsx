import type * as React from "react";
import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { flushSync } from "react-dom";
import {
  useSidebar,
  Button,
  PortalContainer,
  Toaster,
  PhoneNavPending,
  Sidebar,
  Segmented,
  ThemeProvider,
  useTheme,
  type ThemePreference,
  Tooltip,
  TooltipProvider,
  Icon,
  icons,
  cn,
} from "@logicplanes/kaeso-ui";
import { useUiText } from "@logicplanes/kaeso-ui/i18n";
import { useMediaQuery, usePhone } from "@logicplanes/kaeso-ui/utils";
import { BESIDE } from "@kaeso-ui-src/hooks/use-compact";
import { NavSheet } from "@kaeso-ui-src/components/app-frame/nav-sheet";
import { watchKeyboard } from "@kaeso-ui-src/utils/keyboard";
import { whenIdle } from "@kaeso-ui-src/utils/when-idle";
import type { NavSection } from "~/lib/nav";
import { DocsSearch } from "./DocsSearch";
import { DocsLanguageMenu, DocsLocale, docsText, useDocsLang } from "~/lib/locale";
import { localizedPath, pageOfPath } from "~/lib/languages";
import { closedByHand, groupId, listPlaces, showCurrent, SIDEBAR_STORAGE_KEY, type ListKind } from "~/lib/places";

// Only a phone loads it, before it is asked for. Without a network the list takes its place.
const PhoneMenu = lazy(() => import("./PhoneMenu").catch(() => ({ default: (props: Omit<DocsNavProps, "kind">) => <DocsNav kind="sheet" {...props} /> })));

const pageOf = (address: string) => pageOfPath(address).path;

/** What the list shows of the page one is on. */
export interface Here {
  /** Without its language, so that changing it leaves everything where it is. */
  page: string;
  /** Counts the pages come to from outside the list, whose row then has to be in sight. */
  arrivals: number;
  /** The groups open because of their page. One stays open when a row elsewhere is pressed: closing it would move that row. */
  held: string[];
  /** Counts what makes a group begin anew: open or closed at once, instead of unfolding while the list looks for its place. */
  turns: Record<string, number>;
}

export default function DocsSidebar({ sections, path }: { sections: NavSection[]; path: string }) {
  const sectionOf = (page: string) => sections.find((s) => s.items.some((it) => pageOf(it.href) === page))?.title;
  const [here, setHere] = useState<Here>(() => {
    const page = pageOf(path);
    const title = sectionOf(page);
    return { page, arrivals: 0, held: title ? [title] : [], turns: {} };
  });
  const [navOpen, setNavOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const opener = useRef<HTMLElement | null>(null);
  useEffect(() => {
    document.querySelectorAll("[data-open-nav]").forEach((b) => b.setAttribute("aria-expanded", String(navOpen)));
  }, [navOpen]);

  const move = (pressed: boolean) => {
    const page = pageOf(location.pathname);
    if (page === here.page) return;
    setNavOpen(false);
    const title = sectionOf(page);
    const target = title ? [title] : [];
    if (pressed) return setHere({ ...here, page, held: [...new Set([...here.held, ...target])] });
    const turns = { ...here.turns };
    for (const t of new Set([...here.held, ...target])) if (closedByHand(t) && here.held.includes(t) !== target.includes(t)) turns[t] = (turns[t] ?? 0) + 1;
    setHere({ page, arrivals: here.arrivals + 1, held: target, turns });
  };
  const moved = useRef(move);
  useLayoutEffect(() => {
    moved.current = move;
  });
  useEffect(() => {
    let pressed = false;
    let places: [Element, number][] = [];
    const onLeave = (e: DocumentEventMap["astro:before-swap"]) => {
      pressed = !!e.sourceElement?.closest("[data-docs-list]");
      places = [...document.querySelectorAll("[data-docs-list], [data-site-nav-list]")].map((list) => [list, list.scrollTop]);
    };
    const onSwap = () => {
      for (const [list, top] of places) list.scrollTop = top;
      // At once, so that the row changes with the page and not a moment after it.
      flushSync(() => moved.current(pressed));
      // The menu that stays open over another language gives the focus back to the button of the page it now stands over.
      if (opener.current) opener.current = document.querySelector<HTMLElement>("[data-open-nav]");
      opener.current?.setAttribute("aria-expanded", String(!!document.querySelector("[data-nav-sheet][role=dialog]")));
    };
    const onOpen = (e?: Event) => {
      e?.preventDefault();
      opener.current = document.querySelector<HTMLElement>("[data-open-nav]");
      setNavOpen(true);
    };
    const onSearch = (e?: Event) => {
      e?.preventDefault();
      setSearchOpen(true);
    };
    const { asked } = document.documentElement.dataset;
    delete document.documentElement.dataset.asked;
    if (asked === "kaeso:open-nav") onOpen();
    if (asked === "kaeso:open-search") onSearch();
    document.addEventListener("astro:before-swap", onLeave);
    document.addEventListener("astro:after-swap", onSwap);
    window.addEventListener("kaeso:open-nav", onOpen);
    window.addEventListener("kaeso:open-search", onSearch);
    return () => {
      document.removeEventListener("astro:before-swap", onLeave);
      document.removeEventListener("astro:after-swap", onSwap);
      window.removeEventListener("kaeso:open-nav", onOpen);
      window.removeEventListener("kaeso:open-search", onSearch);
    };
  }, []);

  const list = {
    sections,
    here,
    onToggle: (title: string) => setHere((h) => ({ ...h, held: h.held.filter((t) => t !== title) })),
    onSearch: () => setSearchOpen(true),
  };

  return (
    <DocsLocale>
      <ThemeProvider>
        <PortalContainer>
          <TooltipProvider>
            <Sidebar.Provider storageKey={SIDEBAR_STORAGE_KEY}>
              <div className="hidden h-full beside:flex">
                <DocsNav kind="beside" {...list} />
              </div>
              <DocsSheet
                navOpen={navOpen}
                setNavOpen={setNavOpen}
                returnFocus={opener}
                menu={
                  <Suspense fallback={<MenuPending />}>
                    <PhoneMenu {...list} foot={<Foot />} />
                  </Suspense>
                }
              >
                <DocsNav kind="sheet" {...list} />
              </DocsSheet>
              <Toaster />
              <DocsSearch sections={sections} open={searchOpen} onOpenChange={setSearchOpen} />
              <SyncCollapsed />
              <ExpandToggle />
            </Sidebar.Provider>
          </TooltipProvider>
        </PortalContainer>
      </ThemeProvider>
    </DocsLocale>
  );
}

export interface DocsNavProps {
  kind: ListKind;
  sections: NavSection[];
  here: Here;
  onToggle: (title: string) => void;
  onSearch: () => void;
}

function DocsNav({ kind, sections, here, onToggle, onSearch }: DocsNavProps) {
  const { lang } = useDocsLang();
  const list = useListPlace(kind, here);
  return (
    <Sidebar aria-label={docsText(lang, "Documentation")}>
      <Sidebar.Brand href={localizedPath(lang, "/")} label={docsText(lang, "Kaeso UI home")}>
        <Button variant="ghost" size="sm" icon={icons.search} aria-label={docsText(lang, "Search")} shortcut={["mod", "k"]} onClick={onSearch} />
        <Sidebar.CollapseToggle />
      </Sidebar.Brand>
      <Sidebar.Content
        ref={list}
        data-docs-list=""
        // It shows the page one is on by itself (`showCurrent`), and otherwise stays where the reader left it.
        data-sidebar-list={undefined}
        onClickCapture={(e) => {
          const heading = (e.target as Element).closest("button[aria-expanded]");
          const section = heading && sections[[...e.currentTarget.children].findIndex((group) => group.contains(heading))];
          if (section) onToggle(section.title);
        }}
      >
        {sections.map((s, i) => (
          <Sidebar.Group
            key={`${s.title}:${here.turns[s.title] ?? 0}`}
            label={i === 0 ? undefined : docsText(lang, s.title)}
            id={groupId(s.title)}
            defaultOpen
            current={here.held.includes(s.title) || s.items.some((it) => pageOf(it.href) === here.page)}
          >
            {s.items.map((it) => (
              <Sidebar.Item
                key={it.title}
                href={it.href}
                active={pageOf(it.href) === here.page}
                trailing={it.external ? <Icon icon={icons.externalLink} size="xs" /> : undefined}
              >
                {i === 0 ? docsText(lang, it.title) : it.title}
              </Sidebar.Item>
            ))}
          </Sidebar.Group>
        ))}
      </Sidebar.Content>
      <Sidebar.Footer className="justify-between gap-8">
        <Foot />
      </Sidebar.Footer>
    </Sidebar>
  );
}

const noSubscription = () => () => undefined;
const rowTop = (list: Element) => {
  const row = list.querySelector('[aria-current="page"]');
  return row ? row.getBoundingClientRect().top - list.getBoundingClientRect().top : undefined;
};

/** The list stays where it is when one of its rows is pressed, and shows the current page after every other way to it. */
function useListPlace(kind: ListKind, { page, arrivals }: Here) {
  const ref = useRef<HTMLDivElement>(null);
  const top = useRef(0);
  const offset = useRef<number | undefined>(undefined);
  const hydrated = useSyncExternalStore(
    noSubscription,
    () => true,
    () => false,
  );
  useLayoutEffect(() => {
    const list = ref.current;
    if (!list) return;
    const comeIntoSight = () => {
      if (!list.scrollTop) list.scrollTop = listPlaces[kind] ?? 0;
      showCurrent(list);
    };
    // Where the page was built it already stands right, and somebody may have scrolled on since.
    if (!list.scrollTop) comeIntoSight();
    offset.current = rowTop(list);
    let height = list.clientHeight;
    const shown = new ResizeObserver(() => {
      if (!height && list.clientHeight) comeIntoSight();
      height = list.clientHeight;
    });
    shown.observe(list);
    const onScroll = () => {
      if (list.clientHeight) listPlaces[kind] = list.scrollTop;
    };
    list.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      shown.disconnect();
      list.removeEventListener("scroll", onScroll);
    };
  }, [kind]);
  // The groups somebody closed are only known to the sidebar now: what goes over the current page's row doesn't move it.
  useLayoutEffect(() => {
    const list = ref.current;
    if (!hydrated || !list) return;
    const [was, is] = [offset.current, rowTop(list)];
    if (was !== undefined && is !== undefined) list.scrollTop += is - was;
  }, [hydrated]);
  useLayoutEffect(() => {
    if (arrivals && ref.current) showCurrent(ref.current);
  }, [arrivals]);
  useLayoutEffect(() => {
    if (ref.current) top.current = ref.current.scrollTop;
  }, [page, arrivals]);
  // A row that becomes the current one may bring itself into view; what is right was settled above.
  useEffect(() => {
    if (ref.current) ref.current.scrollTop = top.current;
  }, [page, arrivals]);
  return ref;
}

function MenuPending() {
  const { lang } = useDocsLang();
  return <PhoneNavPending aria-label={docsText(lang, "Documentation")} brandHref={localizedPath(lang, "/")} brandLabel={docsText(lang, "Kaeso UI home")} />;
}

const Foot = () => (
  <>
    <ThemeSwitch />
    <DocsLanguageMenu />
  </>
);

function ThemeSwitch() {
  const t = useUiText();
  const { theme, setTheme } = useTheme();
  return (
    <Segmented
      aria-label={t("themeMenu.theme", "Theme")}
      size="sm"
      value={theme}
      onValueChange={(value) => setTheme(value as ThemePreference)}
      options={[
        { value: "system", icon: icons.themeSystem, "aria-label": t("themeMenu.system", "System") },
        { value: "light", icon: icons.themeLight, "aria-label": t("themeMenu.light", "Light") },
        { value: "dark", icon: icons.themeDark, "aria-label": t("themeMenu.dark", "Dark") },
      ]}
    />
  );
}

function SyncCollapsed() {
  const { collapsed } = useSidebar();
  useEffect(() => {
    const apply = () => {
      if (collapsed) document.documentElement.setAttribute("data-sidebar-collapsed", "");
      else document.documentElement.removeAttribute("data-sidebar-collapsed");
    };
    apply();
    document.addEventListener("astro:after-swap", apply);
    return () => document.removeEventListener("astro:after-swap", apply);
  }, [collapsed]);
  return null;
}

const PEEK_DELAY = 750;
const PEEK_LEAVE = 160;

// In the island rather than in each page, so it stays above every page's own sticky bar.
function ExpandToggle() {
  const { collapsed, setCollapsed, peeking, setPeeking, shortcut } = useSidebar();
  const { lang } = useDocsLang();
  const intent = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(intent.current), []);
  const label = docsText(lang, "Expand sidebar");
  return (
    <Tooltip content={label} {...(shortcut ? { shortcut: ["["] } : {})}>
      <button
        type="button"
        data-sidebar-expand=""
        data-sidebar-follows=""
        aria-label={label}
        aria-expanded={false}
        onPointerDown={() => clearTimeout(intent.current)}
        onClick={(e) => {
          clearTimeout(intent.current);
          setCollapsed(false, { animate: e.detail > 0 });
        }}
        onPointerEnter={() => {
          clearTimeout(intent.current);
          if (!peeking) intent.current = setTimeout(() => setPeeking(true), PEEK_DELAY);
        }}
        onPointerLeave={(e) => {
          clearTimeout(intent.current);
          if (!peeking) return;
          const doc = e.currentTarget.ownerDocument;
          intent.current = setTimeout(() => {
            if (!doc.querySelector("[data-nav-sheet]")?.matches(":hover")) setPeeking(false);
          }, PEEK_LEAVE);
        }}
        className={cn(
          "k-expand fixed top-18 left-12 z-20 hidden size-32 cursor-pointer items-center justify-center rounded-sidebar text-fg-secondary transition-control tap-target hover:bg-fill-2 hover:text-fg active:bg-fill-3 focus-ring",
          collapsed && "beside:inline-flex",
        )}
      >
        <Icon icon={icons.sidebar} size="sm" />
      </button>
    </Tooltip>
  );
}

function DocsSheet({
  navOpen,
  setNavOpen,
  returnFocus,
  menu,
  children,
}: {
  navOpen: boolean;
  setNavOpen: (o: boolean) => void;
  returnFocus: React.RefObject<HTMLElement | null>;
  /** What a phone shows in place of the sidebar. */
  menu: React.ReactNode;
  children: React.ReactNode;
}) {
  const { peeking, setPeeking } = useSidebar();
  const phone = usePhone();
  // Known until it has closed, since only then the focus goes back: to the button that opened it, and nowhere after a peek.
  const [asked, setAsked] = useState(false);
  if ((navOpen || peeking) && asked !== navOpen) setAsked(navOpen);
  // A window that becomes wide has the sidebar itself.
  const beside = useMediaQuery(BESIDE);
  useEffect(() => {
    if (beside) setNavOpen(false);
  }, [beside, setNavOpen]);
  const [built, setBuilt] = useState(false);
  useEffect(() => (phone ? whenIdle(() => setBuilt(true)) : undefined), [phone]);
  useEffect(() => (phone ? watchKeyboard() : undefined), [phone]);
  return (
    <NavSheet
      screen={phone}
      built={phone && built}
      open={navOpen || peeking}
      peek={peeking && !navOpen}
      {...(asked ? { returnFocus } : {})}
      onOpenChange={(o) => {
        if (!o) {
          setNavOpen(false);
          setPeeking(false);
        }
      }}
    >
      {phone ? menu : children}
    </NavSheet>
  );
}
