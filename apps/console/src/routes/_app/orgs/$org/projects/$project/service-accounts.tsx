import { createFileRoute } from "@tanstack/react-router";
import { serviceAccountsQuery } from "~/api/queries/members";
import { unlessShown } from "~/api/unless-shown";
import { ServiceAccountsPage, type ServiceAccountsSearch } from "~/features/project/service-accounts/service-accounts-page";

const serviceAccountsSearch = (s: Record<string, unknown>): ServiceAccountsSearch => ({
  ...(typeof s.account === "string" ? { account: s.account } : {}),
  ...(s.scope === "archived" || s.scope === "all" ? { scope: s.scope } : {}),
  ...(s.create === true || s.create === "true" ? { create: true } : {}),
});

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/service-accounts")({
  validateSearch: serviceAccountsSearch,
  loaderDeps: ({ search }) => ({ archived: !!serviceAccountsSearch(search).scope }),
  loader: ({ context, params, deps, cause }) => unlessShown(context.queryClient, cause, serviceAccountsQuery(params.org, params.project, deps.archived)),
  component: ServiceAccounts,
});

function ServiceAccounts() {
  const { org, project } = Route.useParams();
  return <ServiceAccountsPage org={org} project={project} search={Route.useSearch({ select: serviceAccountsSearch, structuralSharing: true })} />;
}
