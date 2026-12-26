import { useMemo } from "react";
import { useNavigate } from "@tanstack/react-router";
import { CommandPalette, useTheme, type CommandGroup, type CommandItem } from "@logicplanes/kaeso-ui";
import { LANGUAGE_NAMES, LOCALES } from "~/i18n/locales";
import { useSiteLocale, useText } from "~/i18n/text";
import type { SearchEntry } from "~/markdown/ast";
import { search, terms, type Hit } from "./search-rank";
import { setSearchOpen, setSearchQuery, useSearchOpen, useSearchQuery } from "./search-store";
import { useSwitchLocale } from "./use-switch-locale";

export interface SearchProps {
  index: SearchEntry[] | null;
}

export default function Search({ index }: SearchProps) {
  const open = useSearchOpen();
  const navigate = useNavigate();
  const { setTheme } = useTheme();
  const t = useText();
  const locale = useSiteLocale();
  const switchLocale = useSwitchLocale();
  const query = useSearchQuery();

  const groups = useMemo<CommandGroup[]>(() => {
    const run = (action: () => void) => () => {
      setSearchOpen(false);
      action();
    };
    const go = (to: string, hash?: string) => run(() => void navigate({ to, ...(hash ? { hash } : {}) }));
    const words = terms(query, locale);
    const wanted = (label: string, keywords: string[] = []) => !words.length || words.every((w) => [label, ...keywords].join(" ").toLowerCase().includes(w));
    const themes: CommandItem[] = [
      { id: "theme:system", label: t("theme.system"), onSelect: run(() => setTheme("system")) },
      { id: "theme:light", label: t("theme.light"), onSelect: run(() => setTheme("light")) },
      { id: "theme:dark", label: t("theme.dark"), onSelect: run(() => setTheme("dark")) },
    ].filter((i) => wanted(i.label));
    const languages: CommandItem[] = LOCALES.filter((l) => l !== locale)
      .map((l) => ({ id: `language:${l}`, label: LANGUAGE_NAMES[l], keywords: [l], onSelect: run(() => switchLocale(l)) }))
      .filter((i) => wanted(i.label, i.keywords));
    const settings = [
      ...(themes.length ? [{ label: t("search.theme"), items: themes }] : []),
      ...(languages.length ? [{ label: t("search.language"), items: languages }] : []),
    ];
    if (!index) return [{ label: t("search.pages"), items: [], loading: true }, ...settings];
    if (!words.length) {
      const pages = index.map((e): CommandItem => ({
        id: e.path,
        label: e.title,
        ...(e.section && e.section !== e.title ? { hint: e.section } : {}),
        onSelect: go(e.path),
      }));
      return [{ label: t("search.pages"), items: pages }, ...settings];
    }
    const found = search(index, query, locale);
    const item = (h: Hit): CommandItem => ({
      id: `${h.kind}:${h.path}#${h.id ?? ""}`,
      label: h.label,
      ...(h.hint && h.hint !== h.label ? { hint: h.hint } : {}),
      ...(h.snippet ? { description: h.snippet } : {}),
      highlight: found.terms,
      onSelect: go(h.path, h.id),
    });
    return [
      ...(found.pages.length ? [{ label: t("search.pages"), items: found.pages.map(item) }] : []),
      ...(found.headings.length ? [{ label: t("search.headings"), items: found.headings.map(item) }] : []),
      ...(found.text.length ? [{ label: t("search.mentioned"), items: found.text.map(item) }] : []),
      ...(found.related.length ? [{ label: t("search.related"), items: found.related.map(item) }] : []),
      ...settings,
    ];
  }, [index, query, navigate, setTheme, t, locale, switchLocale]);

  return (
    <CommandPalette
      open={open}
      onOpenChange={setSearchOpen}
      groups={groups}
      hotkey={false}
      keyHints={false}
      filter={false}
      query={query}
      onQueryChange={setSearchQuery}
      placeholder={t("search.placeholder")}
      emptyText={t("search.empty")}
    />
  );
}
