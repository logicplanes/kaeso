import { createFileRoute } from "@tanstack/react-router";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { customProvidersQuery } from "~/api/queries/custom-providers";
import { platformKeysQuery } from "~/api/queries/orgs";
import { orgUsageQuery } from "~/api/queries/usage";
import { loadedOrgRights } from "~/auth/session";
import { OrgProvidersPage, type ProvidersSearch } from "~/features/org-home/providers-page";
import { resolvePeriod } from "~/format/presets";

const providersSearch = (s: Record<string, unknown>): ProvidersSearch => ({
  ...(s.tab === "custom" ? { tab: "custom" } : {}),
  ...(s.add === true || s.add === "true" ? { add: true } : {}),
  ...(typeof s.key === "string" && s.key ? { key: s.key } : {}),
  ...(typeof s.replace === "string" && s.replace ? { replace: s.replace } : {}),
});

export const Route = createFileRoute("/_app/orgs/$org/providers")({
  validateSearch: providersSearch,
  // The keys, the custom providers, and the platform keys that name who added a key. The tabs count the keys
  // and the custom providers, so the page waits for those two: a count arriving after the first frame moves the tabs.
  loader: async ({ context: { queryClient }, params: { org } }) => {
    const rights = loadedOrgRights(queryClient, org);
    const last30 = resolvePeriod({});
    if (rights.has("provider_credentials.view") && rights.has("usage.org.view") && rights.has("costs.org.view"))
      void queryClient.prefetchQuery(orgUsageQuery(org, last30.from, last30.to, "billed_to"));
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
