import { useCallback, useMemo, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Icon, ProviderBadge, SourceBadge, icons } from "@logicplanes/kaeso-ui";
import { orgMemberByIdQuery } from "~/api/queries/by-id";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { modelTokensQuery } from "~/api/queries/model-tokens";
import { orgProjectsQuery } from "~/api/queries/projects";
import type { SplitBy } from "~/api/queries/usage-split";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights, useSession } from "~/auth/session";
import { useOrgServiceAccounts } from "~/features/org/party";
import { keyLabel, serviceAccountName, useKeysById, useParties } from "~/features/project/keys/party";
import { useSourceNames } from "~/features/project/sources/names";
import { clientKind, clientLabel } from "~/format/clients";
import { tail } from "~/format/id-tail";
import { errorKindLabel } from "~/format/labels";
import { t } from "~/i18n";
import { useById } from "~/kaeso/by-id";
import { partyText, sharedNames, userLabel, type PartyLabel } from "~/kaeso/party";
import { PartyAvatar } from "~/kaeso/party-avatar";
import { ProjectPicture } from "~/kaeso/project-picture";
import { useProviders } from "~/kaeso/providers";
import { routeOf } from "./routes";

export interface Named {
  label: string;
  /** The name and the address apart, for somebody whose `label` has both. */
  person?: { name: string; email: string } | undefined;
  mark?: ReactNode | undefined;
}

// Stands while a name is on its way: an id would be read as one.
const LOADING = "…";

const personNamed = (who: PartyLabel): Named => ({
  label: partyText(who),
  mark: <PartyAvatar kind="user" label={who} />,
  ...(who.email ? { person: { name: who.name, email: who.email } } : {}),
});

/** What a group of a split is called, and the mark it has everywhere: only for those that are drawn, as a name can cost a request. */
export function useNames(org: string, keysOf: string | undefined, project: string | undefined, hasKeys: boolean) {
  const session = useSession();
  const rights = useOrgRights(org);
  const projects = useQuery({ ...orgProjectsQuery(org, true), enabled: !project });
  const credentials = useQuery({ ...orgCredentialsQuery(org), enabled: rights.has("provider_credentials.view") });
  const keys = useKeysById(org, keysOf ?? "", !!keysOf);
  const mayKeys = useProjectRights(org, keysOf ?? "").has("keys.all.view");
  // Requests with an identity provider's token count under it as under a key.
  const tokens = useQuery({ ...modelTokensQuery(org, keysOf ?? ""), enabled: hasKeys && !!keysOf && mayKeys });
  const parties = useParties(org, project ?? "");
  const accounts = useOrgServiceAccounts(org, !project);
  const sources = useSourceNames(org, keysOf ?? "");
  const providers = useProviders(org);
  const members = useById(
    useCallback((id: string) => orgMemberByIdQuery(org, id), [org]),
    !project && rights.has("members.view"),
  );
  const shared = useMemo(() => sharedNames([session.user, ...members.found.map((m) => m.user)]), [session.user, members.found]);
  const member = (key: string): Named => {
    const [kind, id = ""] = key.split(":");
    const ref = { kind: kind === "service_account" ? ("service_account" as const) : ("user" as const), id };
    if (project) {
      const party = parties.label(ref);
      if (ref.kind === "user") return personNamed(party);
      return { label: serviceAccountName(party.name), mark: <PartyAvatar kind={ref.kind} label={party} /> };
    }
    if (ref.kind === "service_account") {
      const name = accounts.find(id)?.name;
      return {
        label: name ? serviceAccountName(name) : t("orgHome.serviceAccount", "Service account"),
        mark: <PartyAvatar kind={ref.kind} label={{ name: name ?? id }} />,
      };
    }
    const member = members.find(id);
    const found = member?.user;
    if (id === session.user.id)
      return {
        label: t("orgHome.nameYou", "{name} (you)", { name: session.user.name }),
        ...(found ? { mark: <PartyAvatar kind="user" label={userLabel(found)} /> } : {}),
      };
    if (!rights.has("members.view") || members.failed(id)) return { label: t("kaeso.analytics.unseenMember", "Member {id}", { id: tail(id) }) };
    if (member === undefined) return { label: LOADING };
    return found ? personNamed(userLabel(found, false, shared)) : { label: t("orgHome.formerMember", "Former member") };
  };
  const key = (id: string): Named => {
    if (id === "playground") return { label: t("project.overview.playground", "Playground") };
    if (id.startsWith("source:")) return { label: sources.asKey(id.slice(7)) };
    const token = tokens.data?.items.find((x) => x.id === id);
    if (token) return { label: token.name, mark: <Icon icon={icons.key} size="sm" /> };
    const found = keys.find(id);
    return { label: found ? keyLabel(found) : found === null ? id : LOADING, mark: <Icon icon={icons.key} size="sm" /> };
  };
  return (by: SplitBy, id: string, given?: string | null): Named => {
    switch (by) {
      case "project": {
        const found = projects.data?.find((p) => p.id === id);
        if (!found && projects.isPending) return { label: LOADING };
        // Who sees only some projects can't tell one that is gone from one of others.
        if (!found && (projects.isError || !rights.has("projects.view.all")))
          return { label: t("kaeso.analytics.unseenProject", "Project {id}", { id: tail(id) }) };
        if (!found) return { label: t("kaeso.analytics.deletedProject", "Deleted project") };
        return { label: found.name, mark: <ProjectPicture org={org} project={found} /> };
      }
      case "model": {
        const [provider = "", ...rest] = id.split("/");
        const model = rest.join("/");
        return model
          ? { label: given || model, mark: <ProviderBadge provider={provider} model={model} decorative /> }
          : { label: t("project.overview.noModel", "No model") };
      }
      case "provider":
        return { label: providers.name(id), mark: <ProviderBadge provider={id} decorative /> };
      case "billed_to": {
        const found = credentials.data?.find((c) => c.id === id);
        if (id === "none") return { label: t("kaeso.analytics.noProviderKey", "No provider key") };
        if (found) return { label: found.name, mark: <ProviderBadge provider={found.provider} decorative /> };
        if (credentials.isLoading) return { label: LOADING };
        return {
          label: credentials.data ? t("orgHome.removedKey", "Removed key") : t("kaeso.analytics.unseenProviderKey", "Provider key {id}", { id: tail(id) }),
        };
      }
      case "member":
        return member(id);
      case "key":
        return key(id);
      case "client":
        return id
          ? { label: clientLabel(id), mark: <SourceBadge kind={clientKind(id)} name={clientLabel(id)} decorative /> }
          : { label: t("kaeso.analytics.noApp", "No app") };
      case "repository":
        return { label: id || t("kaeso.analytics.noRepository", "No repository") };
      // The log names a branch with its repository before it, `acme/shop:main`, and one sent without a repository as `:main`.
      case "branch":
        return { label: id.replace(/^:/, "").replace(/:(?=[^:]*$)/, " · ") || t("kaeso.analytics.noBranch", "No branch") };
      case "error_kind":
        return { label: id ? errorKindLabel(id) : t("kaeso.analytics.otherFailures", "Other failures") };
      case "source": {
        if (id === "gateway") return { label: t("project.overview.gateway", "Gateway") };
        const found = sources.source(id);
        return { label: sources.name(id), ...(found ? { mark: <SourceBadge kind={found.kind} name={found.name} decorative /> } : {}) };
      }
      case "route": {
        const { label, provider } = routeOf(id);
        return provider ? { label, mark: <ProviderBadge provider={provider} name={providers.name(provider)} /> } : { label };
      }
    }
  };
}
