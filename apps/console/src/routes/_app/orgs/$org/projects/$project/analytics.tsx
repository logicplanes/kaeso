import { createFileRoute } from "@tanstack/react-router";
import { AnalyticsPage } from "~/features/project/analytics-page";
import { askAhead, boardSearch, PROJECT_SPLITS, usualOf } from "~/kaeso/analytics/address";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/analytics")({
  validateSearch: boardSearch,
  loaderDeps: ({ search }) => boardSearch(search),
  loader: ({ context, params, deps }) => void askAhead(context.queryClient, params, usualOf(PROJECT_SPLITS), deps),
  component: Analytics,
});

function Analytics() {
  const { org, project } = Route.useParams();
  return <AnalyticsPage org={org} project={project} by={usualOf(PROJECT_SPLITS)} search={Route.useSearch({ select: boardSearch, structuralSharing: true })} />;
}
