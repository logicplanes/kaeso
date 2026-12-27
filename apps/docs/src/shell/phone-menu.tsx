import { Icon, SiteNav, icons, type SiteNavFamily, type SiteNavPage } from "@logicplanes/kaeso-ui";
import { homePath, localizedPath, pathWithinLocale } from "~/i18n/locales";
import { useSiteLocale, useText } from "~/i18n/text";
import { CHANGELOG, Foot, REPOSITORY, StarCount, foldNav, type DocsSidebarProps } from "./docs-sidebar";
import { SIDEBAR_STORAGE_KEY } from "./list-place";

/** The menu that fills a phone's screen: every page, in its group. */
export default function PhoneMenu({ nav, stars, place }: DocsSidebarProps) {
  const t = useText();
  const locale = useSiteLocale();
  const current = localizedPath(place.page, locale);
  const families = nav.map((group, i): SiteNavFamily => {
    const shown = new Map(foldNav(group.items, [current]).map(({ item, folded }) => [item, folded]));
    const pages: SiteNavPage[] = group.items.map((item) => ({
      id: pathWithinLocale(item.path),
      title: item.label,
      href: item.path,
      depth: item.depth,
      tucked: !shown.has(item),
      ...(shown.get(item) ? { trailing: <Icon icon={icons.chevronRight} size="xs" /> } : {}),
    }));
    if (i === 0)
      pages.push(
        { id: "changelog", title: t("nav.changelog"), href: CHANGELOG[locale], external: true },
        { id: "star", title: t("nav.star"), href: REPOSITORY, external: true, trailing: <StarCount stars={stars} /> },
      );
    return { id: group.id, title: group.label, pages };
  });
  return (
    <SiteNav
      aria-label={t("site.navigation")}
      brandHref={homePath(locale)}
      brandLabel={t("site.home")}
      pages="titles"
      search={t("nav.find")}
      families={families}
      current={place.page}
      storageKey={SIDEBAR_STORAGE_KEY}
      foot={<Foot />}
    />
  );
}
