import { useCallback, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { orgMemberByIdQuery, orgServiceAccountByIdQuery } from "~/api/queries/by-id";
import { platformKeysQuery } from "~/api/queries/orgs";
import type { ServiceAccountView } from "~/api/generated/types";
import { useOrgRights, useSession } from "~/auth/session";
import { projectRightsAs, useViewAs } from "~/auth/view-as";
import { t } from "~/i18n";
import { useById, type ById, type Find } from "~/kaeso/by-id";
import { partyText, sharedNames, userLabel, type PartyLabel, type PartyRef } from "~/kaeso/party";

export function useOrgPartyLabel(org: string): (p: PartyRef) => PartyLabel {
  const session = useSession();
  const rights = useOrgRights(org);
  const { find, found } = useById(
    useCallback((id: string) => orgMemberByIdQuery(org, id), [org]),
    rights.has("members.view"),
  );
  const shared = useMemo(() => sharedNames([session.user, ...found.map((m) => m.user)]), [session.user, found]);
  const keys = useQuery({ ...platformKeysQuery(org, true), enabled: rights.has("platform_keys.view") });
  return useCallback(
    (p: PartyRef) => {
      const named = (name: string): PartyLabel => ({ name, you: false });
      if (p.kind === "system") return named(t("org.party.system", "System"));
      if (p.kind === "user") {
        if (p.id === session.user.id) return userLabel(session.user, true);
        if (!p.id) return named(t("org.party.member", "A member"));
        const member = find(p.id);
        return member ? userLabel(member.user, false, shared) : { ...named(p.id), waits: member === undefined };
      }
      if (p.kind === "org_platform_key") {
        const name = keys.data?.find((k) => k.id === p.id)?.name ?? p.id;
        return named(name ? t("org.party.platformKey", "Platform key {name}", { name }) : t("org.party.platformKeyUnnamed", "Platform key"));
      }
      if (p.kind === "api_key") return named(p.id ? t("org.party.apiKey", "API key {id}", { id: p.id }) : t("org.party.apiKeyUnnamed", "API key"));
      if (p.kind === "service_account")
        return named(p.id ? t("org.party.serviceAccount", "Service account {id}", { id: p.id }) : t("org.party.serviceAccountUnnamed", "Service account"));
      return named(p.id ?? p.kind);
    },
    [keys.data, find, session.user, shared],
  );
}

export function useOrgPartyName(org: string): (p: PartyRef) => string {
  const label = useOrgPartyLabel(org);
  return useCallback((p: PartyRef) => (label(p).waits ? "…" : partyText(label(p))), [label]);
}

/** The organization's service accounts by id. The gateway names those the person may see; a preview shows only what the previewed one may. */
export function useOrgServiceAccounts(org: string, enabled: boolean): Pick<ById<ServiceAccountView>, "find" | "failed"> {
  const view = useViewAs();
  const { find, failed } = useById(
    useCallback((id: string) => orgServiceAccountByIdQuery(org, id), [org]),
    enabled,
  );
  const shown = useCallback(
    (find: Find<ServiceAccountView>): Find<ServiceAccountView> =>
      (id) => {
        const account = find(id);
        const rights = account && projectRightsAs(org, account.project_id, view)?.rights;
        return rights && !rights.has("service_accounts.view") ? null : account;
      },
    [org, view],
  );
  return { find: useMemo(() => shown(find), [shown, find]), failed };
}
