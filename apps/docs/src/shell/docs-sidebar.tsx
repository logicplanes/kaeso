import { Suspense, lazy, useEffect, useState } from "react";
import { useLocation } from "@tanstack/react-router";
import { Icon, Button, Sidebar, Text, icons } from "@logicplanes/kaeso-ui";
import { useFormatters } from "@logicplanes/kaeso-ui/i18n";
import { homePath, type Locale } from "~/i18n/locales";
import { useSiteLocale, useText } from "~/i18n/text";
import type { NavGroup, NavItem } from "~/markdown/ast";
import { useHydrating } from "./hydrating";
import { LanguageButton } from "./language-button";
import { ThemeSwitch } from "./theme-switch";
import { prefetchSearch } from "./search-load";
import { openSearch } from "./search-store";

export function SearchButton({ tooltip = true }: { tooltip?: boolean }) {
  const t = useText();
  const locale = useSiteLocale();
  const prefetch = () => prefetchSearch(locale);
  return (
    <Button
      variant="ghost"
      size="sm"
      icon={icons.search}
      aria-label={t("search.open")}
      aria-haspopup="dialog"
      tooltip={tooltip}
      onClick={openSearch}
      onPointerEnter={prefetch}
      onFocus={prefetch}
    />
  );
}

const CHANGELOG: Record<Locale, string> = {
  en: "https://kaeso.app/changelog",
  de: "https://kaeso.app/de/changelog",
  "zh-CN": "https://kaeso.app/zh-CN/changelog",
};

const REPOSITORY = "https://github.com/logicplanes/kaeso";
const STARS_SHOWN_FROM = 100;

const LanguageMenu = lazy(() => import("./menus"));

function StarCount({ stars }: { stars: number | null }) {
  const { formatNumber } = useFormatters();
  return (
    <>
      {stars !== null && stars >= STARS_SHOWN_FROM && (
        <Text variant="caption" tone="tertiary" tabular>
          {formatNumber(stars, { notation: "compact", maximumFractionDigits: 1 })}
        </Text>
      )}
      <Icon icon={icons.externalLink} size="xs" />
    </>
  );
}

// A page's sub-pages show around the page you're on; elsewhere they fold under it, which a chevron beside it says.
export function foldNav(items: NavItem[], path: string): { item: NavItem; folded: boolean }[] {
  const out: { item: NavItem; folded: boolean }[] = [];
  const end = (k: number) => {
    let j = k + 1;
    while (j < items.length && (items[j]?.depth ?? 0) > (items[k]?.depth ?? 0)) j++;
    return j;
  };
  const walk = (from: number, to: number) => {
    for (let k = from; k < to;) {
      const item = items[k];
      const e = end(k);
      if (!item) break;
      const parent = e > k + 1;
      const open = parent && items.slice(k, e).some((i) => i.path === path);
      out.push({ item, folded: parent && !open });
      if (open) walk(k + 1, e);
      k = e;
    }
  };
  walk(0, items.length);
  return out;
}

export function DocsSidebar({ nav, stars }: { nav: NavGroup[]; stars: number | null }) {
  const t = useText();
  const [opening, setOpening] = useState(false);
  const hydrating = useHydrating();
  const languageButton = <LanguageButton onClick={() => setOpening(true)} />;
  const locale = useSiteLocale();
  const pathname = useLocation({ select: (l) => l.pathname.replace(/\/+$/, "") || "/" });
  useEffect(() => {
    document.querySelector('[data-docs-nav] [aria-current="page"]')?.scrollIntoView({ block: "nearest" });
  }, []);
  return (
    <Sidebar aria-label={t("site.navigation")} data-docs-nav="">
      <Sidebar.Brand href={homePath(locale)} label={t("site.home")}>
        <SearchButton />
        <Sidebar.CollapseToggle />
      </Sidebar.Brand>
      <Sidebar.Content>
        {nav.map((group, i) => (
          <Sidebar.Group
            key={group.id}
            id={group.id}
            {...(group.label ? { label: group.label } : {})}
            defaultOpen={false}
            current={group.items.some((item) => item.path === pathname)}
          >
            {foldNav(group.items, pathname).map(({ item, folded }) => (
              <Sidebar.Item
                key={item.path}
                href={item.path}
                active={pathname === item.path}
                depth={item.depth}
                {...(folded ? { trailing: <Icon icon={icons.chevronRight} size="xs" /> } : {})}
              >
                {item.label}
              </Sidebar.Item>
            ))}
            {i === 0 && (
              <>
                <Sidebar.Item href={CHANGELOG[locale]} trailing={<Icon icon={icons.externalLink} size="xs" />}>
                  {t("nav.changelog")}
                </Sidebar.Item>
                <Sidebar.Item href={REPOSITORY} trailing={<StarCount stars={stars} />}>
                  {t("nav.star")}
                </Sidebar.Item>
              </>
            )}
          </Sidebar.Group>
        ))}
      </Sidebar.Content>
      <Sidebar.Footer className="justify-between gap-8">
        <ThemeSwitch />
        {/* The menu's code loads after the page is taken over: until then its button notes a click, and the menu opens on loading. */}
        {hydrating ? (
          languageButton
        ) : (
          <Suspense fallback={languageButton}>
            <LanguageMenu opening={opening} />
          </Suspense>
        )}
      </Sidebar.Footer>
    </Sidebar>
  );
}
