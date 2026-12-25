import { useCallback, useEffect } from "react";
import { PhoneNav, icons, type CommandGroup, type CommandItem } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { usePaletteGroups } from "./palette-ui";

/** The first of what a search found: what Enter does with it, and whether the menu stays open for that. */
export interface Found {
  open: () => void;
  stays: boolean;
}

export interface PhoneSearchProps {
  query: string;
  onFirst: (first: Found | undefined) => void;
  /** Hears in words what was found, for screen readers. */
  onSaid: (said: string) => void;
  onPlaces: () => void;
}

const has = (item: CommandItem, words: string[]) => {
  const text = [item.label, ...(item.keywords ?? [])].join(" ").toLowerCase();
  return words.every((w) => text.includes(w));
};

// What the palette opens on a page of its own, such as the other organizations, the menu has in its list of places; what
// stands there is found by name, too.
function matching(groups: CommandGroup[], words: string[], onPlaces: () => void): (CommandGroup & { stays?: boolean })[] {
  return groups.flatMap((g) => {
    const inner = g.items.flatMap((i) => (i.id === "switch:org" ? (i.children ?? []) : []));
    return [
      { ...g, items: g.items.filter((i) => i.onSelect && has(i, words)) },
      { label: g.label, stays: true, items: g.items.filter((i) => i.children && has(i, words)).map((i) => ({ ...i, onSelect: onPlaces })) },
      ...inner.map((c) => ({ ...c, items: c.items.filter((i) => has(i, words)) })),
    ].filter((found) => found.items.length);
  });
}

/** What the command palette finds, as rows of the phone's menu. */
export function PhoneSearch({ query, onFirst, onSaid, onPlaces }: PhoneSearchProps) {
  const close = useCallback(() => undefined, []);
  const { groups, incomplete } = usePaletteGroups(close, true, query.trim());
  const found = matching(groups, query.trim().toLowerCase().split(/\s+/), onPlaces);
  const count = found.reduce((n, g) => n + g.items.length, 0);
  const first = found[0]?.items[0]?.onSelect;
  const stays = !!found[0]?.stays;
  const empty = groups.some((g) => g.loading)
    ? t("shell.menu.searching", "Searching…")
    : incomplete
      ? t("shell.palette.incomplete", "Not every key could be searched. Try again in a moment.")
      : t("shell.palette.empty", "Nothing matches. Try another word.");
  const said = count ? t("shell.menu.found", "{count, plural, one {# result} other {# results}}", { count }) : empty;
  useEffect(() => {
    onFirst(first && { open: first, stays });
    // An emptied field has no first result any more, or Enter would open the last one.
    return () => onFirst(undefined);
  }, [first, stays, onFirst]);
  useEffect(() => {
    onSaid(said);
  }, [said, onSaid]);
  useEffect(() => () => onSaid(""), [onSaid]);
  if (!count) return <PhoneNav.Note>{empty}</PhoneNav.Note>;
  return (
    <>
      {found.map((g, i) => (
        <PhoneNav.Group key={`${g.label ?? ""}:${i}`} label={g.label}>
          {g.items.map((item) => (
            <PhoneNav.Item key={item.id} icon={item.icon ?? icons.search} hint={item.hint} stays={!!g.stays} onClick={item.onSelect}>
              {item.label}
            </PhoneNav.Item>
          ))}
        </PhoneNav.Group>
      ))}
      {incomplete && <PhoneNav.Note>{t("shell.palette.incomplete", "Not every key could be searched. Try again in a moment.")}</PhoneNav.Note>}
    </>
  );
}
