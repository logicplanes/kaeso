import { createFileRoute } from "@tanstack/react-router";
import { serviceAccountsQuery } from "~/api/queries/members";
import { ServiceAccountsPage, type ServiceAccountsSearch } from "~/features/project/service-accounts/service-accounts-page";

const serviceAccountsSearch = (s: Record<string, unknown>): ServiceAccountsSearch => ({
  ...(typeof s.account === "string" ? { account: s.account } : {}),
  ...(s.scope === "archived" || s.scope === "all" ? { scope: s.scope } : {}),
  ...(s.create === true || s.create === "true" ? { create: true } : {}),
});

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/service-accounts")({
  validateSearch: serviceAccountsSearch,
  loaderDeps: ({ search }) => ({ archived: !!serviceAccountsSearch(search).scope }),
  loader: ({ context, params, deps, cause }) => {
    const list = serviceAccountsQuery(params.org, params.project, deps.archived);
    const accounts = context.queryClient.prefetchQuery(list);
    // Another tab of the page leaves its header where it is while the list is asked for again.
    return cause === "stay" && context.queryClient.getQueryData(list.queryKey) ? undefined : accounts;
  },
  component: ServiceAccounts,
});

function ServiceAccounts() {
  const { org, project } = Route.useParams();
  return <ServiceAccountsPage org={org} project={project} search={Route.useSearch({ select: serviceAccountsSearch, structuralSharing: true })} />;
}
