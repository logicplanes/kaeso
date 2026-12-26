import { useEffect, useMemo, useState } from "react";
import { navigate } from "astro:transitions/client";
import { CommandPalette, icons, type CommandGroup, type IconName } from "@logicplanes/kaeso-ui";
import { localizedPath } from "~/lib/languages";
import type { NavItem, NavSection } from "~/lib/nav";
import { matchReason, nearness, ranked, type MatchLabels, type SearchIndex } from "~/lib/search";
import { ALSO } from "~/lib/search-words";
import { docsText, loadDocsTexts, useDocsLang, type DocsLang } from "~/lib/locale";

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
  const [ready, setReady] = useState<{ lang: DocsLang; index: SearchIndex } | null>(null);
  const index = ready?.lang === lang ? ready.index : null;
  useEffect(() => {
    if (!open || index) return;
    let current = true;
    void Promise.all([import("~/generated/search.json"), loadDocsTexts(lang)]).then(([m]) => {
      if (current) setReady({ lang, index: m.default });
    });
    return () => {
      current = false;
    };
  }, [open, index, lang]);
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
    return ranked(sections, (it: NavItem, s) => nearness(labelOf(it, s), index?.[slugOf(it)], alsoOf(slugOf(it)), query, t, docsText(lang, s.title))).map(
      (s) => {
        const section = docsText(lang, s.title);
        const overview = s.title === "Overview";
        return {
          label: section,
          items: s.items.map((it) => {
            const label = labelOf(it, s);
            const entry = overview ? undefined : index?.[slugOf(it)];
            const reason = entry && query.trim() ? matchReason(label, entry, query, t, labels, section) : null;
            return {
              id: it.href,
              label,
              icon: it.icon ? icons[it.icon as IconName] : icons.code,
              hint: reason ?? (overview ? undefined : section),
              onSelect: go(it.href),
            };
          }) as CommandGroup["items"],
        };
      },
    );
  }, [sections, onOpenChange, lang, query, index]);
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
