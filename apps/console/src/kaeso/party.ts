import { t } from "~/i18n";

export type PartyRef = { kind: string; id?: string | null | undefined };

export interface PartyLabel {
  name: string;
  you: boolean;
  avatarUrl?: string | undefined;
  /** Their address, when somebody else in the same list has this name. */
  email?: string | undefined;
  /** The name is still on its way; until then `name` is the id. */
  waits?: boolean | undefined;
}

interface Person {
  name: string;
  email?: string | null | undefined;
  avatar_url?: string | null | undefined;
}

// Names that read the same: whatever their case, their spaces and the way Unicode writes them. Upper case first, as "ß" has none of its own.
const sameName = (name: string) => name.normalize("NFKC").toUpperCase().toLowerCase().replace(/\s+/g, " ").trim();

/** The names that several of a list's people share, however often each is given. */
export function sharedNames(people: Iterable<{ id: string; name: string }>): ReadonlySet<string> {
  const first = new Map<string, string>();
  const shared = new Set<string>();
  for (const { id, name } of people) {
    const key = sameName(name);
    if ((first.get(key) ?? id) !== id) shared.add(key);
    else first.set(key, id);
  }
  return shared;
}

export const userLabel = ({ name, email, avatar_url }: Person, you = false, shared?: ReadonlySet<string>): PartyLabel => ({
  name,
  you,
  avatarUrl: avatar_url ?? undefined,
  // "(you)" tells the signed-in person apart already.
  email: (!you && shared?.has(sameName(name)) && email) || undefined,
});

/** The name, with the address when somebody else in the list has the same one. */
export const toldApart = ({ name, email }: Pick<PartyLabel, "name" | "email">): string =>
  email ? t("kaeso.party.withAddress", "{name} ({email})", { name, email }) : name;

export const partyText = (label: PartyLabel): string => (label.you ? t("kaeso.party.you", "{name} (you)", { name: label.name }) : toldApart(label));
