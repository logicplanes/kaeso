import { createFileRoute } from "@tanstack/react-router";
import { OrgAnalyticsPage } from "~/features/org-home/org-analytics-page";
import { askAhead, boardSearch, ORG_SPLITS, splitAt, splitOr } from "~/kaeso/analytics/address";

export const Route = createFileRoute("/_app/orgs/$org/analytics_/$view")({
  validateSearch: boardSearch,
  // Hardly anyone comes by an address from before the board, so what knows those loads only then.
  beforeLoad: ({ params, location }) =>
    splitAt(params.view, ORG_SPLITS) ? undefined : import("~/kaeso/analytics/moved").then((m) => m.leadOn(params, location.search)),
  loaderDeps: ({ search }) => boardSearch(search),
  loader: ({ context, params, deps }) => void askAhead(context.queryClient, params, splitOr(params.view, ORG_SPLITS), deps),
  component: AnalyticsView,
});

function AnalyticsView() {
  const { org, view } = Route.useParams();
  return <OrgAnalyticsPage org={org} by={splitOr(view, ORG_SPLITS)} search={Route.useSearch({ select: boardSearch, structuralSharing: true })} />;
}
