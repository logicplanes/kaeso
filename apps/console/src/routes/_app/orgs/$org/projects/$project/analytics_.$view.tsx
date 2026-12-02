import { createFileRoute, notFound } from "@tanstack/react-router";
import { AnalyticsPage } from "~/features/project/analytics-page";
import { analyticsSearch, PROJECT_VIEWS, type ProjectView } from "~/kaeso/overview/views";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/analytics_/$view")({
  validateSearch: analyticsSearch,
  beforeLoad: ({ params }) => {
    if (!PROJECT_VIEWS.includes(params.view as ProjectView)) throw notFound();
  },
  // The efficiency view's forecast draws a spend budget's meter under it, so the project's limits are in before the first
  // frame: drawn without them, the cell grew and moved what's under it when they came.
  loader: ({ context: { queryClient }, params: { org, project, view } }) =>
    view === "efficiency"
      ? Promise.allSettled([import("~/api/queries/route-prefetch").then((m) => m.prefetchProjectLimits(queryClient, org, project))])
      : undefined,
  component: AnalyticsView,
});

function AnalyticsView() {
  const { org, project, view } = Route.useParams();
  return (
    <AnalyticsPage org={org} project={project} view={view as ProjectView} search={Route.useSearch({ select: analyticsSearch, structuralSharing: true })} />
  );
}
