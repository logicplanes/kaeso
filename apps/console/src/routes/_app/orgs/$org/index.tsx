import { createFileRoute } from "@tanstack/react-router";
import { orgProjectsQuery, orgRetirementsQuery } from "~/api/queries/projects";
import { monthByProjectQuery } from "~/api/queries/usage";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { orgRights, sessionQuery } from "~/auth/session";
import { preloadOrgOverview, RetiringProjects } from "~/features/org-home/org-overview-parts";
import { utcDay } from "~/format/period";
import { OrgOverviewPage } from "~/features/org-home/org-overview-page";

export const Route = createFileRoute("/_app/orgs/$org/")({
  loader: async ({ context: { queryClient }, params: { org } }) => {
    // Started here rather than when the page mounts, the split parts' code and data are in sooner, and a part whose code
    // is in by then draws with the page instead of when React reveals it.
    preloadOrgOverview();
    void queryClient.prefetchQuery(whatsNewQuery);
    void queryClient.prefetchQuery(orgProjectsQuery(org, true));
    const session = queryClient.getQueryData(sessionQuery.queryKey);
    if (session && orgRights(session, org).has("costs.org.view")) void queryClient.prefetchQuery(monthByProjectQuery(org, utcDay(new Date())));
    void import("@logicplanes/kaeso-ui/charts/sparkline");
    // The retiring-models warning sits above the activity, so the page waits for this short list: arriving after the first
    // frame, it pushed everything under it down. The layout route waits for the providers meanwhile, so it costs no extra trip.
    await queryClient.prefetchQuery(orgRetirementsQuery(org));
    if (queryClient.getQueryData(orgRetirementsQuery(org).queryKey)?.data.length) await RetiringProjects.preload().catch(() => undefined);
  },
  component: Overview,
});

function Overview() {
  return <OrgOverviewPage org={Route.useParams().org} />;
}
