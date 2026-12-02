import { createFileRoute, notFound } from "@tanstack/react-router";
import { limitsQuery } from "~/api/queries/limits";
import { projectRightsQuery, sessionQuery } from "~/auth/session";
import { AnalyticsPage } from "~/features/project/analytics-page";
import { analyticsSearch, PROJECT_VIEWS, type ProjectView } from "~/kaeso/overview/views";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/analytics_/$view")({
  validateSearch: analyticsSearch,
  beforeLoad: ({ params }) => {
    if (!PROJECT_VIEWS.includes(params.view as ProjectView)) throw notFound();
  },
  // The efficiency view's forecast draws a spend budget's meter under it, so the project's limits are in before the first
  // frame: drawn without them, the cell grew and moved what's under it when they came. The project's gate loaded the rights.
  loader: async ({ context: { queryClient }, params: { org, project, view } }) => {
    if (view !== "efficiency") return;
    const session = queryClient.getQueryData(sessionQuery.queryKey);
    const access = session && queryClient.getQueryData(projectRightsQuery(session, org, project).queryKey);
    if (access?.rights.has("limits.view")) await Promise.allSettled([queryClient.prefetchQuery(limitsQuery(org, project, { level: "project" }))]);
  },
  component: AnalyticsView,
});

function AnalyticsView() {
  const { org, project, view } = Route.useParams();
  return (
    <AnalyticsPage org={org} project={project} view={view as ProjectView} search={Route.useSearch({ select: analyticsSearch, structuralSharing: true })} />
  );
}
