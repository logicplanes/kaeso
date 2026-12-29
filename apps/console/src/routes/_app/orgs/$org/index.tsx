import { createFileRoute } from "@tanstack/react-router";
import { inTime } from "~/api/in-time";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { overviewQuery } from "~/api/queries/overview";
import { orgProjectsQuery } from "~/api/queries/projects";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { loadedOrgRights } from "~/auth/session";
import { preloadOrgOverview, TodayBoard } from "~/features/org-home/org-overview-parts";
import { OrgOverviewPage } from "~/features/org-home/org-overview-page";

export const Route = createFileRoute("/_app/orgs/$org/")({
  loader: async ({ context: { queryClient }, params: { org } }) => {
    // Started here rather than when the page mounts, the split parts' code and data are in sooner, and a part whose code
    // is in by then draws with the page instead of when React reveals it.
    preloadOrgOverview();
    void queryClient.prefetchQuery(orgProjectsQuery(org, true));
    // Whether there are provider keys is said where nothing waits for somebody, and decides how tall that is.
    if (loadedOrgRights(queryClient, org).has("provider_credentials.view")) void queryClient.prefetchQuery(orgCredentialsQuery(org));
    // What's new decides whether the release banner stands over the board, and the board draws whole in its first frame.
    // The layout route waits for the providers meanwhile, so none of them costs an extra trip.
    await Promise.allSettled([TodayBoard.preload(), queryClient.prefetchQuery(whatsNewQuery), inTime(queryClient, overviewQuery(org))]);
  },
  component: Overview,
});

function Overview() {
  return <OrgOverviewPage org={Route.useParams().org} />;
}
