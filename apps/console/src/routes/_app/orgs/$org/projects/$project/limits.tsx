import { createFileRoute } from "@tanstack/react-router";
import { limitsQuery } from "~/api/queries/limits";
import { catalogueQuery } from "~/api/queries/models";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { loadedProjectRights } from "~/auth/rights";
import { loadedOrgRights } from "~/auth/session";
import { LimitsPage, type LimitsSearch } from "~/features/project/limits/limits-page";

const limitsSearch = (s: Record<string, unknown>): LimitsSearch => ({
  ...(s.level === "project" || s.level === "member" || s.level === "key" ? { level: s.level } : {}),
  ...(s.sort === "used" ? { sort: "used" as const } : {}),
  ...(typeof s.provider === "string" && /^[a-z0-9]+(-[a-z0-9]+)*$/.test(s.provider) ? { provider: s.provider } : {}),
  ...(s.add === true || s.add === "true" ? { add: true } : {}),
});

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/limits")({
  validateSearch: limitsSearch,
  // The provider filter shows when the catalogue and the organization's keys name more than one provider, so they are in
  // with the limits: a filter added to the header after the first frame moved the actions beside it.
  loader: ({ context: { queryClient }, params: { org, project } }) =>
    Promise.all([
      queryClient.prefetchQuery(limitsQuery(org, project)),
      loadedProjectRights(queryClient, org, project).has("models.view") && queryClient.prefetchQuery(catalogueQuery(org, project)),
      loadedOrgRights(queryClient, org).has("provider_credentials.view") && queryClient.prefetchQuery(orgCredentialsQuery(org)),
    ]),
  component: Limits,
});

function Limits() {
  const { org, project } = Route.useParams();
  return <LimitsPage org={org} project={project} search={Route.useSearch({ select: limitsSearch, structuralSharing: true })} />;
}
