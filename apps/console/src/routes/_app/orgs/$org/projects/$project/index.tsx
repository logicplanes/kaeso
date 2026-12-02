import { createFileRoute } from "@tanstack/react-router";
import { limitsQuery } from "~/api/queries/limits";
import { projectRightsQuery, sessionQuery } from "~/auth/session";
import { preloadProjectOverview, ShareCard } from "~/features/project/overview-parts";
import { OverviewPage } from "~/features/project/overview-page";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/")({
  loader: async ({ context: { queryClient }, params: { org, project } }) => {
    // Started here rather than when the page mounts, the split parts' code and the spend limit are in sooner, and a part
    // whose code is in by then draws with the page instead of when React reveals it. The project's gate loaded the rights.
    preloadProjectOverview();
    const session = queryClient.getQueryData(sessionQuery.queryKey);
    const access = session && queryClient.getQueryData(projectRightsQuery(session, org, project).queryKey);
    if (access?.rights.has("limits.view")) void queryClient.prefetchQuery(limitsQuery(org, project, { level: "project" }));
    void import("@logicplanes/kaeso-ui/charts/sparkline");
    // The share button sits before Open analytics in the header: drawn after the first frame, it pushed that button aside.
    await ShareCard.preload().catch(() => undefined);
  },
  component: Overview,
});

function Overview() {
  const { org, project } = Route.useParams();
  return <OverviewPage org={org} project={project} />;
}
