import { Suspense, lazy, useRef, useState } from "react";
import { Icon, Button, PhoneNavPending, Sidebar, Text, icons, useInNavigationSheet } from "@logicplanes/kaeso-ui";
import { useFormatters } from "@logicplanes/kaeso-ui/i18n";
import { homePath, localizedPath, type Locale } from "~/i18n/locales";
import { useSiteLocale, useText } from "~/i18n/text";
import type { NavGroup, NavItem } from "~/markdown/ast";
import { useHydrating } from "./hydrating";
import { LanguageButton } from "./language-button";
import { openedByHand, useKeptPlace, type useListPlace } from "./list-place";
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

export const CHANGELOG: Record<Locale, string> = {
  en: "https://kaeso.app/changelog",
  de: "https://kaeso.app/de/changelog",
  "zh-CN": "https://kaeso.app/zh-CN/changelog",
};

export const REPOSITORY = "https://github.com/logicplanes/kaeso";
const STARS_SHOWN_FROM = 100;

const LanguageMenu = lazy(() => import("./menus"));
// Only a phone loads it, before it is asked for. Without a network the list takes its place.
const PhoneMenu = lazy(() => import("./phone-menu").catch(() => ({ default: DocsList })));

export function StarCount({ stars }: { stars: number | null }) {
  const { formatNumber } = useFormatters();
  return (
    stars !== null &&
    stars >= STARS_SHOWN_FROM && (
      <Text variant="caption" tone="secondary" tabular>
        {formatNumber(stars, { notation: "compact", maximumFractionDigits: 1 })}
      </Text>
    )
  );
}

// A page's sub-pages show around the page you're on, and stay while you choose others from the list; elsewhere they fold
// under it, which a chevron beside it says.
export function foldNav(items: NavItem[], paths: string[]): { item: NavItem; folded: boolean }[] {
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
      const open = parent && items.slice(k, e).some((i) => paths.includes(i.path));
      out.push({ item, folded: parent && !open });
      if (open) walk(k + 1, e);
      k = e;
    }
  };
  walk(0, items.length);
  return out;
}

export interface DocsSidebarProps {
  nav: NavGroup[];
  stars: number | null;
  place: ReturnType<typeof useListPlace>;
}

/** The list of pages: beside the page and in the sheet of a small window, and on a phone the menu that fills its screen. */
export function DocsSidebar({ phone, ...props }: DocsSidebarProps & { phone: boolean }) {
  const t = useText();
  const locale = useSiteLocale();
  if (!useInNavigationSheet() || !phone) return <DocsList {...props} />;
  return (
    <Suspense fallback={<PhoneNavPending aria-label={t("site.navigation")} brandHref={homePath(locale)} brandLabel={t("site.home")} />}>
      <PhoneMenu {...props} />
    </Suspense>
  );
}

export function Foot() {
  const [opening, setOpening] = useState(false);
  const hydrating = useHydrating();
  const languageButton = <LanguageButton onClick={() => setOpening(true)} />;
  return (
    <>
      <ThemeSwitch />
      {/* The menu's code loads after the page is taken over: until then its button notes a click, and the menu opens on loading. */}
      {hydrating ? (
        languageButton
      ) : (
        <Suspense fallback={languageButton}>
          <LanguageMenu opening={opening} />
        </Suspense>
      )}
    </>
  );
}

function DocsList({ nav, stars, place }: DocsSidebarProps) {
  const t = useText();
  const hydrating = useHydrating();
  const locale = useSiteLocale();
  const list = useRef<HTMLDivElement>(null);
  useKeptPlace(list, place, hydrating);
  const [opened] = useState(() => nav.filter((group) => openedByHand(group.id)).map((group) => group.id));
  // The build knows no groups that somebody opened. Drawn anew they are open at once, instead of unfolding on every visit.
  const turn = (id: string) => `${!hydrating && opened.includes(id) ? "opened" : "built"}:${place.turns[id] ?? 0}`;
  const current = localizedPath(place.page, locale);
  const around = [current, ...place.held.map((page) => localizedPath(page, locale))];
  return (
    <Sidebar aria-label={t("site.navigation")}>
      <Sidebar.Brand href={homePath(locale)} label={t("site.home")}>
        <SearchButton />
        <Sidebar.CollapseToggle />
      </Sidebar.Brand>
      <Sidebar.Content
        ref={list}
        data-docs-list=""
        // It shows the page one is on by itself (`useKeptPlace`), and otherwise stays where the reader left it.
        data-sidebar-list={undefined}
        onClickCapture={(e) => {
          const pressed = (e.target as Element).closest("a, button[aria-expanded]");
          const group = nav[[...e.currentTarget.children].findIndex((child) => child.contains(pressed))];
          const elsewhere = e.metaKey || e.ctrlKey || e.shiftKey || e.altKey;
          if (pressed instanceof HTMLAnchorElement) {
            if (!elsewhere) place.press(pressed.pathname);
          } else if (pressed && group) place.toggle(group);
        }}
      >
        {nav.map((group, i) => (
          <Sidebar.Group
            key={`${group.id}:${turn(group.id)}`}
            id={group.id}
            {...(group.label ? { label: group.label } : {})}
            defaultOpen={false}
            current={group.items.some((item) => around.includes(item.path))}
          >
            {foldNav(group.items, around).map(({ item, folded }) => (
              <Sidebar.Item
                key={item.path}
                href={item.path}
                active={current === item.path}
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
                <Sidebar.Item
                  href={REPOSITORY}
                  trailing={
                    <>
                      <StarCount stars={stars} />
                      <Icon icon={icons.externalLink} size="xs" />
                    </>
                  }
                >
                  {t("nav.star")}
                </Sidebar.Item>
              </>
            )}
          </Sidebar.Group>
        ))}
      </Sidebar.Content>
      <Sidebar.Footer className="justify-between gap-8">
        <Foot />
      </Sidebar.Footer>
    </Sidebar>
  );
}
