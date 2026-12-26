import { useCallback, useEffect } from "react";
import { findCommands, PhoneNav, type CommandGroup } from "@logicplanes/kaeso-ui";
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

/** How many of one kind the menu draws; more letters narrow them down. */
const MOST = 12;

// What the palette opens on a page of its own is found here by name; the menu has a list of places for the switches themselves.
function matching(groups: CommandGroup[], query: string, onPlaces: () => void): (CommandGroup & { stays?: boolean })[] {
  return findCommands(groups, query)
    .flatMap((g) => [
      { ...g, items: g.items.filter((i) => i.onSelect).slice(0, MOST) },
      { ...g, stays: true, items: g.items.filter((i) => i.id.startsWith("switch:") && i.children).map((i) => ({ ...i, onSelect: onPlaces })) },
    ])
    .filter((found) => found.items.length);
}

const loads = (groups: CommandGroup[]): boolean => groups.some((g) => g.loading || g.items.some((i) => i.children && loads(i.children)));

/** What the command palette finds, as rows of the phone's menu. */
export function PhoneSearch({ query, onFirst, onSaid, onPlaces }: PhoneSearchProps) {
  const close = useCallback(() => undefined, []);
  const { groups, incomplete } = usePaletteGroups(close, true, query.trim());
  const found = matching(groups, query, onPlaces);
  const count = found.reduce((n, g) => n + g.items.length, 0);
  const first = found[0]?.items[0]?.onSelect;
  const stays = !!found[0]?.stays;
  const empty = loads(groups)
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
        <PhoneNav.Group key={`${String(g.label)}:${i}`} label={g.label}>
          {g.items.map((item) => (
            <PhoneNav.Item key={item.id} icon={item.icon} hint={item.hint} stays={!!g.stays} onClick={item.onSelect}>
              {item.label}
            </PhoneNav.Item>
          ))}
        </PhoneNav.Group>
      ))}
      {incomplete && <PhoneNav.Note>{t("shell.palette.incomplete", "Not every key could be searched. Try again in a moment.")}</PhoneNav.Note>}
    </>
  );
}
