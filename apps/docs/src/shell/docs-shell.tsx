import { useEffect, useState } from "react";
import { Outlet } from "@tanstack/react-router";
import { AppFrame, Sidebar, TooltipProvider } from "@logicplanes/kaeso-ui";
import { homePath, type Locale } from "~/i18n/locales";
import { useText } from "~/i18n/text";
import type { NavGroup, SearchEntry } from "~/markdown/ast";
import { loadSearchIndex } from "~/site/data";
import { DocsSidebar, SearchButton } from "./docs-sidebar";
import { loadSearchComponent, type SearchComponent } from "./search-load";
import { listenForSearchKey, setSearchOpen, useSearchOpen } from "./search-store";
import { toast } from "./toast";

const SEARCH_PRELOAD_DELAY = 1500;

export function DocsShell({ locale, nav, stars }: { locale: Locale; nav: NavGroup[]; stars: number | null }) {
  const t = useText();
  const searchOpen = useSearchOpen();
  const [Search, setSearch] = useState<{ component: SearchComponent } | null>(null);
  const [index, setIndex] = useState<{ locale: Locale; entries: SearchEntry[] } | null>(null);
  useEffect(listenForSearchKey, []);
  useEffect(() => {
    const id = setTimeout(() => void loadSearchComponent().catch(() => undefined), SEARCH_PRELOAD_DELAY);
    return () => clearTimeout(id);
  }, []);
  useEffect(() => {
    if (!searchOpen) return;
    let current = true;
    const failed = () => {
      if (!current) return;
      setSearchOpen(false);
      toast.error(t("search.loadFailed"), { id: "search-load" });
    };
    if (!Search) loadSearchComponent().then((component) => current && setSearch({ component }), failed);
    if (index?.locale !== locale) loadSearchIndex(locale).then((entries) => current && setIndex({ locale, entries }), failed);
    return () => {
      current = false;
    };
  }, [searchOpen, Search, index, locale, t]);
  return (
    <TooltipProvider>
      <Sidebar.Provider storageKey="kaeso-docs:sidebar">
        <AppFrame
          sidebar={<DocsSidebar nav={nav} stars={stars} />}
          brandHref={homePath(locale)}
          brandLabel={t("site.home")}
          phoneActions={<SearchButton tooltip={false} />}
        >
          <Outlet />
        </AppFrame>
      </Sidebar.Provider>
      {Search && <Search.component index={index?.locale === locale ? index.entries : null} />}
    </TooltipProvider>
  );
}
