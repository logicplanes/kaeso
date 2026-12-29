import { createFileRoute } from "@tanstack/react-router";
import { AnalyticsPage } from "~/features/project/analytics-page";
import { askAhead, boardSearch, PROJECT_SPLITS, splitAt, splitOr } from "~/kaeso/analytics/address";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/analytics_/$view")({
  validateSearch: boardSearch,
  // Hardly anyone comes by an address from before the board, so what knows those loads only then.
  beforeLoad: ({ params, location }) =>
    splitAt(params.view, PROJECT_SPLITS) ? undefined : import("~/kaeso/analytics/moved").then((m) => m.leadOn(params, location.search)),
  loaderDeps: ({ search }) => boardSearch(search),
  loader: ({ context, params, deps }) => void askAhead(context.queryClient, params, splitOr(params.view, PROJECT_SPLITS), deps),
  component: AnalyticsView,
});

function AnalyticsView() {
  const { org, project, view } = Route.useParams();
  return (
    <AnalyticsPage org={org} project={project} by={splitOr(view, PROJECT_SPLITS)} search={Route.useSearch({ select: boardSearch, structuralSharing: true })} />
  );
}
