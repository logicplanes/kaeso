import { useEffect, useMemo, useState } from "react";
import { navigate } from "astro:transitions/client";
import { CommandPalette, icons, type CommandGroup, type IconName } from "@logicplanes/kaeso-ui";
import { localizedPath } from "~/lib/languages";
import type { NavItem, NavSection } from "~/lib/nav";
import { matchReason, nearness, ranked, type MatchLabels, type SearchIndex } from "~/lib/search";
import { ALSO } from "~/lib/search-words";
import { docsText, loadDocsTexts, useDocsLang, type DocsLang } from "~/lib/locale";

interface GuideSection {
  path: string;
  id: string;
  title: string;
  text: string;
}

interface Hit {
  near: number | null;
  item: CommandGroup["items"][number];
}

/** What stands on a page and has an address of its own: an icon, or a heading of a guide. */
interface Part {
  path: string;
  hash: string;
  label: string;
  text: string;
  also: string[];
  hint: string;
  icon: IconName;
}
interface Parts {
  title: string;
  parts: Part[];
}

async function loadParts(lang: DocsLang, guidePages: NavItem[]): Promise<Parts[]> {
  const [guides, list] = await Promise.all([
    import(`../generated/guides.${lang}.json`) as Promise<{ default: GuideSection[] }>,
    import("~/generated/icons.json"),
  ]);
  const guideOf = (path: string) => guidePages.find((page) => page.href === localizedPath(lang, path));
  return [
    {
      title: "Guides",
      parts: guides.default.map(({ path, id, title, text }) => ({
        path,
        hash: `#${id}`,
        label: title,
        text,
        also: [],
        hint: guideOf(path)?.title ?? "",
        icon: (guideOf(path)?.icon ?? "docs") as IconName,
      })),
    },
    {
      title: "Icons",
      parts: list.default.map(({ name, says, also }) => ({
        path: "/icons",
        hash: `#${name}`,
        label: name,
        text: says,
        also,
        hint: says,
        icon: name as IconName,
      })),
    },
  ];
}

const PARTS_SHOWN = 6;
const nearest = (hits: Hit[]) =>
  hits
    .filter((hit) => hit.near !== null)
    .sort((x, y) => x.near! - y.near!)
    .slice(0, PARTS_SHOWN);
/** The last of the ways `nearness` finds a page by a name. */
const NAMED = 5;

export function DocsSearch({ sections, open, onOpenChange }: { sections: NavSection[]; open: boolean; onOpenChange: (o: boolean) => void }) {
  const { lang } = useDocsLang();
  const [query, setQuery] = useState("");
  // Cleared as the dialog opens, not as it closes: the closing dialog keeps its results while it fades.
  const [wasOpen, setWasOpen] = useState(open);
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) setQuery("");
  }
  // Every page carries the sidebar; the index and the page's whole dictionary are only needed once someone searches.
  const [ready, setReady] = useState<{ lang: DocsLang; index: SearchIndex; parts: Parts[] } | null>(null);
  const index = ready?.lang === lang ? ready.index : null;
  useEffect(() => {
    if (!open || index) return;
    let current = true;
    void Promise.all([import("~/generated/search.json"), loadParts(lang, sections[0]?.items ?? []), loadDocsTexts(lang)]).then(([m, parts]) => {
      if (current) setReady({ lang, index: m.default, parts });
    });
    return () => {
      current = false;
    };
  }, [open, index, lang, sections]);
  const groups = useMemo<CommandGroup[]>(() => {
    const t = (english: string) => docsText(lang, english);
    const labels: MatchLabels = {
      part: t("Part"),
      prop: t("Prop"),
      description: t("Description"),
      example: t("Example"),
      named: (label, name) =>
        t("{label}: {name}")
          .replace("{label}", () => label)
          .replace("{name}", () => name),
    };
    const go = (href: string) => () => {
      onOpenChange(false);
      void navigate(href);
    };
    const slugOf = (it: NavItem) => (it.href === localizedPath(lang, "/") ? "" : (it.href.split("/").pop() ?? ""));
    const alsoOf = (slug: string) => [slug, ...(index?.[slug]?.was ?? [])].flatMap((s, i) => [...(i ? [s] : []), ...(ALSO[s] ?? [])]);
    const labelOf = (it: NavItem, s: NavSection) => (s.title === "Overview" ? docsText(lang, it.title) : it.title);
    const pages = sections.map((s) => {
      const section = docsText(lang, s.title);
      const start = s.title === "Overview";
      return {
        label: section,
        items: s.items.map((it): Hit => {
          const label = labelOf(it, s);
          const slug = slugOf(it);
          const entry = start ? undefined : index?.[slug];
          const reason = entry && query.trim() ? matchReason(label, entry, query, t, labels, section) : null;
          return {
            near: nearness(label, index?.[slug], alsoOf(slug), query, t, section),
            item: {
              id: it.href,
              label,
              icon: it.icon ? icons[it.icon as IconName] : icons.code,
              hint: reason ?? (start ? undefined : section),
              onSelect: go(it.href),
            },
          };
        }),
      };
    });
    const inside = query.trim() ? (ready?.lang === lang ? ready.parts : []) : [];
    const parts = inside.map((group) => ({
      label: docsText(lang, group.title),
      items: nearest(
        group.parts.map((part): Hit => {
          const near = nearness(part.label, { parts: [], props: [], description: part.text, examples: [] }, part.also, query, t);
          const href = localizedPath(lang, part.path) + part.hash;
          return {
            // After every page that is called so, or that others call so, and before those that only mention it.
            near: near === null ? null : NAMED + (near + 1) / 100,
            item: { id: href, label: part.label, icon: icons[part.icon], hint: t(part.hint), onSelect: go(href) },
          };
        }),
      ),
    }));
    return ranked([...pages, ...parts], (hit: Hit) => hit.near).map((group) => ({
      label: group.label,
      items: group.items.map((hit) => hit.item),
    }));
  }, [sections, onOpenChange, lang, query, index, ready]);
  return (
    <CommandPalette
      open={open}
      onOpenChange={onOpenChange}
      groups={groups}
      query={query}
      onQueryChange={setQuery}
      filter={false}
      placeholder={docsText(lang, "Search pages, components, props and examples")}
      emptyText={docsText(lang, "Nothing matches. Try a component or a prop name.")}
    />
  );
}
