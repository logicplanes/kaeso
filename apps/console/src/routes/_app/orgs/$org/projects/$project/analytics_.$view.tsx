import { createFileRoute, notFound, redirect } from "@tanstack/react-router";
import { AnalyticsPage } from "~/features/project/analytics-page";
import { analyticsSearch, movedProjectView, PROJECT_VIEWS, type ProjectView } from "~/kaeso/overview/views";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/analytics_/$view")({
  validateSearch: analyticsSearch,
  beforeLoad: ({ params, location }) => {
    const moved = movedProjectView(params.view, (location.search as { by?: unknown }).by);
    if (moved)
      throw redirect({
        to: "/orgs/$org/projects/$project/analytics/$view",
        params: { ...params, view: moved },
        search: analyticsSearch(location.search),
        replace: true,
      });
    if (!PROJECT_VIEWS.includes(params.view as ProjectView)) throw notFound();
  },
  component: AnalyticsView,
});

function AnalyticsView() {
  const { org, project, view } = Route.useParams();
  return (
    <AnalyticsPage org={org} project={project} view={view as ProjectView} search={Route.useSearch({ select: analyticsSearch, structuralSharing: true })} />
  );
}
