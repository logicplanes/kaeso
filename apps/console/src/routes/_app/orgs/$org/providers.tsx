import { createFileRoute } from "@tanstack/react-router";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { customProvidersQuery } from "~/api/queries/custom-providers";
import { orgMembersQuery, platformKeysQuery } from "~/api/queries/orgs";
import { loadedOrgRights } from "~/auth/session";
import { OrgProvidersPage, type ProvidersSearch } from "~/features/org-home/providers-page";

const providersSearch = (s: Record<string, unknown>): ProvidersSearch => (s.tab === "custom" ? { tab: "custom" } : {});

export const Route = createFileRoute("/_app/orgs/$org/providers")({
  validateSearch: providersSearch,
  // The keys, the custom providers, and the members and platform keys that name who added each key. The tabs count the keys
  // and the custom providers, so the page waits for those two: a count arriving after the first frame moves the tabs.
  loader: async ({ context: { queryClient }, params: { org } }) => {
    const rights = loadedOrgRights(queryClient, org);
    if (rights.has("members.view")) void queryClient.prefetchQuery(orgMembersQuery(org));
    if (rights.has("platform_keys.view")) void queryClient.prefetchQuery(platformKeysQuery(org, true));
    await Promise.all([
      rights.has("provider_credentials.view") && queryClient.prefetchQuery(orgCredentialsQuery(org)),
      rights.has("providers.custom.view") && queryClient.prefetchQuery(customProvidersQuery(org)),
    ]);
  },
  component: Providers,
});

function Providers() {
  return <OrgProvidersPage org={Route.useParams().org} search={Route.useSearch({ select: providersSearch, structuralSharing: true })} />;
}
