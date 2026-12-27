import { demos } from "./demos";
import families from "./families.json";
import { localizedPath, type DocsLang } from "./languages";
import { docsText } from "./locale";

export interface NavItem {
  title: string;
  href: string;
  icon?: string;
  external?: boolean;
}
export interface NavSection {
  title: string;
  items: NavItem[];
}

export const overview: NavItem[] = [
  { icon: "home", title: "Overview", href: "/" },
  { icon: "download", title: "Installation", href: "/installation" },
  { icon: "themeLight", title: "Theming", href: "/theming" },
  { icon: "board", title: "Icons", href: "/icons" },
  { icon: "moveUp", title: "Moving up", href: "/moving-up" },
  { icon: "agent", title: "For agents", href: "/for-agents" },
  { icon: "time", title: "Changelog", href: "/changelog", external: true },
];

const pages = Object.values(demos)
  .filter((p) => !p.moved)
  .sort((a, b) => a.title.localeCompare(b.title));
const itemOf = (p: (typeof pages)[number]): NavItem => ({ title: p.title, href: `/components/${p.slug}` });

export const components: NavItem[] = pages.map(itemOf);
const byFamily: NavSection[] = families.map((family) => ({ title: family, items: pages.filter((p) => p.group === family).map(itemOf) }));

export function sections(lang: DocsLang): NavSection[] {
  const local = (items: NavItem[]) => items.map((it) => ({ ...it, href: it.external ? kaesoApp(lang, it.href) : localizedPath(lang, it.href) }));
  return [{ title: "Overview", items: local(overview) }, ...byFamily.map((s) => ({ ...s, items: local(s.items) }))];
}

/** The page before this one and the one after it, in the menu's order, named in the page's language. */
export function steps(lang: DocsLang, here: string): { before?: NavItem | undefined; after?: NavItem | undefined } {
  const [start, ...families] = sections(lang);
  const pages = [...(start?.items ?? []).map((it) => ({ ...it, title: docsText(lang, it.title) })), ...families.flatMap((s) => s.items)].filter(
    (it) => !it.external,
  );
  const at = pages.findIndex((it) => it.href === here);
  return at < 0 ? {} : { before: pages[at - 1], after: pages[at + 1] };
}

export const GITHUB = "https://github.com/logicplanes/kaeso";

/** An address on kaeso.app in the page's language, such as its changelog. */
export const kaesoApp = (lang: DocsLang, path: string) => `https://kaeso.app${lang === "en" ? "" : `/${lang}`}${path}`;
