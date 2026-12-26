import { createFileRoute } from "@tanstack/react-router";
import { inTime } from "~/api/in-time";
import { limitsQuery, monthSpendBudget } from "~/api/queries/limits";
import { latestLogsQuery } from "~/api/queries/latest-logs";
import { projectRightsQuery, sessionQuery } from "~/auth/session";
import { HomeFigures, Limit, preloadProjectOverview, ShareCard } from "~/features/project/overview-parts";
import { OverviewPage } from "~/features/project/overview-page";
import { homeSearch } from "~/kaeso/overview/home-search";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/")({
  validateSearch: homeSearch,
  loader: async ({ context: { queryClient }, params: { org, project } }) => {
    // Started here rather than when the page mounts, the split parts' code and the spend limit are in sooner, and a part
    // whose code is in by then draws with the page instead of when React reveals it. The project's gate loaded the rights.
    preloadProjectOverview();
    const session = queryClient.getQueryData(sessionQuery.queryKey);
    const access = session && queryClient.getQueryData(projectRightsQuery(session, org, project).queryKey);
    const limits = access?.rights.has("limits.view") ? queryClient.prefetchQuery(limitsQuery(org, project, { level: "project" })) : undefined;
    const newest = latestLogsQuery(org, project);
    const latest = session?.request_logs && access?.rights.has("logs.metadata.view") ? inTime(queryClient, newest) : undefined;
    const empty = latest?.then(() =>
      access && queryClient.getQueryData(newest.queryKey)?.length === 0
        ? import("~/features/project/empty-cells").then((m) => m.emptyCells(queryClient, org, project, access.rights))
        : undefined,
    );
    void Promise.allSettled([import("@logicplanes/kaeso-ui/charts/sparkline")]);
    // The share button sits before the period in the header, and a monthly spend budget's meter grows the month's cell:
    // drawn after the first frame, they pushed what is beside and under them, as the figures' own code would. Whether there is any request yet decides how the
    // figures stand beside the newest ones.
    await Promise.allSettled([ShareCard.preload(), HomeFigures.preload(), limits, empty]);
    if (monthSpendBudget(queryClient.getQueryData(limitsQuery(org, project, { level: "project" }).queryKey))) await Promise.allSettled([Limit.preload()]);
  },
  component: Overview,
});

function Overview() {
  const { org, project } = Route.useParams();
  return <OverviewPage org={org} project={project} search={Route.useSearch()} />;
}
