import { createFileRoute } from "@tanstack/react-router";
import { inTime } from "~/api/in-time";
import { overviewQuery } from "~/api/queries/overview";
import { preloadProjectOverview, ShareCard, TodayBoard } from "~/features/project/overview-parts";
import { OverviewPage } from "~/features/project/overview-page";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/")({
  loader: async ({ context: { queryClient }, params: { org, project } }) => {
    // Started here rather than when the page mounts, the split parts' code and data are in sooner, and a part whose code
    // is in by then draws with the page instead of when React reveals it. The project's gate loaded the rights.
    preloadProjectOverview();
    await Promise.allSettled([ShareCard.preload(), TodayBoard.preload(), inTime(queryClient, overviewQuery(org, project))]);
  },
  component: Overview,
});

function Overview() {
  return <OverviewPage {...Route.useParams()} />;
}
