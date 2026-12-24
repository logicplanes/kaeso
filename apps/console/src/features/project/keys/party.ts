import { useCallback } from "react";
import type { KeyState } from "@logicplanes/kaeso-ui";
import type { KeyView, MemberUser, MemberView, ProjectMemberView, ServiceAccountView, WhoAmI } from "~/api/generated/types";
import { keyByIdQuery, orgMemberByIdQuery, projectMemberByIdQuery, serviceAccountByIdQuery } from "~/api/queries/by-id";
import { allKeysQuery } from "~/api/queries/keys";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { useOrgRights, useSession } from "~/auth/session";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { useById, useLoadedList, type Find } from "~/kaeso/by-id";
import { partyText, userLabel, type PartyLabel, type PartyRef } from "~/kaeso/party";

export const asKeyState = (s: string): KeyState => (s === "disabled" || s === "expired" || s === "archived" ? s : "active");

export const keyLabel = (k: Pick<KeyView, "name" | "replaced_by">): string =>
  k.replaced_by ? t("keys.replacedName", "{name} (replaced)", { name: k.name }) : k.name;

export const serviceAccountName = (name: string) => t("keys.party.serviceAccount", "{name} (service account)", { name });

const userId = (m: { user: MemberUser }) => m.user.id;
const ownId = (x: { id: string }) => x.id;

interface People {
  member: Find<ProjectMemberView>;
  outsider: Find<MemberView>;
  account: Find<ServiceAccountView>;
}

function labelOf(p: PartyRef, session: WhoAmI, people: People): PartyLabel {
  const named = (name: string): PartyLabel => ({ name, you: false });
  if (p.kind === "system") return named(t("keys.party.system", "System"));
  if (p.kind === "user") {
    if (p.id === session.user.id) return userLabel(session.user, true);
    if (!p.id) return named(t("keys.party.aMember", "A member"));
    // Owners and admins act in every project without being its members, so whom the project doesn't know, the organization may.
    const member = people.member(p.id);
    const person = member === null ? people.outsider(p.id) : member;
    return person ? userLabel(person.user) : { ...named(p.id), waits: person === undefined };
  }
  if (p.kind === "service_account") {
    if (!p.id) return named(t("keys.party.aServiceAccount", "A service account"));
    const account = people.account(p.id);
    return { ...named(account?.name ?? p.id), waits: account === undefined };
  }
  if (p.kind === "org_platform_key")
    return named(p.id ? t("keys.party.platformKey", "Platform key {id}", { id: p.id }) : t("keys.party.aPlatformKey", "Platform key"));
  if (p.kind === "api_key") return named(p.id ? t("keys.party.apiKey", "API key {id}", { id: p.id }) : t("keys.party.anApiKey", "API key"));
  return named(p.id ?? p.kind);
}

/** Names whoever a project's page shows: `label` as it draws, `load` for all of them at once, such as for a download. */
export function useParties(org: string, project: string) {
  const session = useSession();
  const rights = useProjectRights(org, project);
  const members = useById((id) => projectMemberByIdQuery(org, project, id), rights.has("project.members.view"));
  const accounts = useById((id) => serviceAccountByIdQuery(org, project, id), rights.has("service_accounts.view"));
  const outsiders = useById((id) => orgMemberByIdQuery(org, id), useOrgRights(org).has("members.view"));
  const memberList = useLoadedList<ProjectMemberView>(projectMembersQuery(org, project), userId);
  const accountList = useLoadedList<ServiceAccountView>(serviceAccountsQuery(org, project, true), ownId);
  const [findMember, findAccount, outsider] = [members.find, accounts.find, outsiders.find];
  const label = useCallback(
    (p: PartyRef) =>
      labelOf(p, session, {
        member: (id) => either(memberList(id), () => findMember(id)),
        outsider,
        account: (id) => either(accountList(id), () => findAccount(id)),
      }),
    [session, memberList, accountList, findMember, findAccount, outsider],
  );
  const load = async (parties: readonly PartyRef[]): Promise<(p: PartyRef) => string> => {
    const ids = (kind: string) => parties.flatMap((p) => (p.kind === kind && p.id && p.id !== session.user.id ? [p.id] : []));
    const [member, account] = await Promise.all([members.load(ids("user")), accounts.load(ids("service_account"))]);
    const stranger = await outsiders.load(ids("user").filter((id) => !member(id)));
    return (p) => partyText(labelOf(p, session, { member, outsider: stranger, account }));
  };
  return { label, load };
}

const either = <T>(listed: T | null | undefined, ask: () => T | null | undefined): T | null | undefined => (listed === null ? ask() : listed);

/** A name in running text: a short mark until it is in, rather than an id that turns into a name. */
export const shownName = (label: PartyLabel): string => (label.waits ? "…" : partyText(label));

export const usePartyLabel = (org: string, project: string): ((p: PartyRef) => PartyLabel) => useParties(org, project).label;

export function usePartyName(org: string, project: string): (p: PartyRef) => string {
  const label = usePartyLabel(org, project);
  return useCallback((p: PartyRef) => shownName(label(p)), [label]);
}

/** A project's keys by id, archived ones too. */
export function useKeysById(org: string, project: string, enabled = true): { find: Find<KeyView>; load: (ids: readonly string[]) => Promise<Find<KeyView>> } {
  const may = useProjectRights(org, project).has("keys.all.view") && enabled;
  const { find, load } = useById((id) => keyByIdQuery(org, project, id), may);
  const listed = useLoadedList<KeyView>(allKeysQuery(org, project, { include_archived: true }), ownId);
  return { find: useCallback((id: string) => (may ? either(listed(id), () => find(id)) : null), [may, listed, find]), load };
}
