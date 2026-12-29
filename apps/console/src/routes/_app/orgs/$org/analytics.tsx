import { createFileRoute } from "@tanstack/react-router";
import { OrgAnalyticsPage } from "~/features/org-home/org-analytics-page";
import { askAhead, boardSearch, ORG_SPLITS, usualOf } from "~/kaeso/analytics/address";

export const Route = createFileRoute("/_app/orgs/$org/analytics")({
  validateSearch: boardSearch,
  loaderDeps: ({ search }) => boardSearch(search),
  loader: ({ context, params, deps }) => void askAhead(context.queryClient, params, usualOf(ORG_SPLITS), deps),
  component: Analytics,
});

function Analytics() {
  return <OrgAnalyticsPage org={Route.useParams().org} by={usualOf(ORG_SPLITS)} search={Route.useSearch({ select: boardSearch, structuralSharing: true })} />;
}
