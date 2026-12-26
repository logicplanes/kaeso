import type * as React from "react";
import { useEffect, useRef, useState } from "react";
import {
  useSidebar,
  Button,
  PortalContainer,
  Toaster,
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
import { NavSheet } from "@kaeso-ui-src/components/app-frame/nav-sheet";
import type { NavSection } from "~/lib/nav";
import { DocsSearch } from "./DocsSearch";
import { DocsLanguageMenu, DocsLocale, docsText, useDocsLang } from "~/lib/locale";
import { localizedPath } from "~/lib/languages";

const clean = (p: string) => p.replace(/\.html$/, "").replace(/\/$/, "") || "/";

export default function DocsSidebar({ sections, path: initial }: { sections: NavSection[]; path: string }) {
  const [path, setPath] = useState(initial);
  const [navOpen, setNavOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const opener = useRef<HTMLElement | null>(null);
  const shown = useRef(initial);
  useEffect(() => {
    document.querySelectorAll("[data-open-nav]").forEach((b) => b.setAttribute("aria-expanded", String(navOpen)));
  }, [navOpen]);
  useEffect(() => {
    const onLoad = () => {
      const now = clean(location.pathname);
      setPath(now);
      // The first page's own load comes late: a navigation opened before it stays.
      if (now !== shown.current) setNavOpen(false);
      shown.current = now;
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
    document.addEventListener("astro:page-load", onLoad);
    window.addEventListener("kaeso:open-nav", onOpen);
    window.addEventListener("kaeso:open-search", onSearch);
    return () => {
      document.removeEventListener("astro:page-load", onLoad);
      window.removeEventListener("kaeso:open-nav", onOpen);
      window.removeEventListener("kaeso:open-search", onSearch);
    };
  }, []);

  const { lang } = useDocsLang();
  const nav = (
    <Sidebar aria-label={docsText(lang, "Documentation")}>
      <Sidebar.Brand href={localizedPath(lang, "/")} label={docsText(lang, "Kaeso UI home")}>
        <Button
          variant="ghost"
          size="sm"
          icon={icons.search}
          aria-label={docsText(lang, "Search")}
          shortcut={["mod", "k"]}
          onClick={() => setSearchOpen(true)}
        />
        <Sidebar.CollapseToggle />
      </Sidebar.Brand>
      <Sidebar.Content>
        {sections.map((s, i) => (
          <Sidebar.Group
            key={s.title}
            label={i === 0 ? undefined : docsText(lang, s.title)}
            id={s.title.toLowerCase()}
            defaultOpen
            current={s.items.some((it) => it.href === path)}
          >
            {s.items.map((it) => (
              <Sidebar.Item
                key={it.href}
                href={it.href}
                active={path === it.href}
                trailing={it.external ? <Icon icon={icons.externalLink} size="xs" /> : undefined}
              >
                {i === 0 ? docsText(lang, it.title) : it.title}
              </Sidebar.Item>
            ))}
          </Sidebar.Group>
        ))}
      </Sidebar.Content>
      <Sidebar.Footer className="justify-between gap-8">
        <ThemeSwitch />
        <DocsLanguageMenu />
      </Sidebar.Footer>
    </Sidebar>
  );

  return (
    <DocsLocale>
      <ThemeProvider>
        <PortalContainer>
          <TooltipProvider>
            <Sidebar.Provider storageKey="docs-sidebar">
              <div className="hidden h-full lg:flex">{nav}</div>
              <DocsSheet navOpen={navOpen} setNavOpen={setNavOpen} returnFocus={opener}>
                {nav}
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
          collapsed && "lg:inline-flex",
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
  children,
}: {
  navOpen: boolean;
  setNavOpen: (o: boolean) => void;
  returnFocus: React.RefObject<HTMLElement | null>;
  children: React.ReactNode;
}) {
  const { peeking, setPeeking } = useSidebar();
  return (
    <NavSheet
      open={navOpen || peeking}
      peek={peeking && !navOpen}
      {...(navOpen ? { returnFocus } : {})}
      onOpenChange={(o) => {
        if (!o) {
          setNavOpen(false);
          setPeeking(false);
        }
      }}
    >
      {children}
    </NavSheet>
  );
}
