import { createFileRoute } from "@tanstack/react-router";
import { inTime } from "~/api/in-time";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { mcpServersQuery } from "~/api/queries/mcp-servers";
import { orgProjectsQuery, orgRetirementsQuery } from "~/api/queries/projects";
import { monthByProjectQuery } from "~/api/queries/usage";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { orgRights, sessionQuery } from "~/auth/session";
import { HomeFigures, preloadOrgOverview, RetiringProjects } from "~/features/org-home/org-overview-parts";
import { utcDay } from "~/format/period";
import { homeSearch } from "~/kaeso/overview/home-search";
import { OrgOverviewPage } from "~/features/org-home/org-overview-page";

export const Route = createFileRoute("/_app/orgs/$org/")({
  validateSearch: homeSearch,
  loader: async ({ context: { queryClient }, params: { org } }) => {
    // Started here rather than when the page mounts, the split parts' code and data are in sooner, and a part whose code
    // is in by then draws with the page instead of when React reveals it.
    preloadOrgOverview();
    const news = queryClient.prefetchQuery(whatsNewQuery);
    const projects = inTime(queryClient, orgProjectsQuery(org, true));
    const session = queryClient.getQueryData(sessionQuery.queryKey);
    const rights = session && orgRights(session, org);
    const spend = rights?.has("costs.org.view") && inTime(queryClient, monthByProjectQuery(org, utcDay(new Date())));
    // Without any, their cells hold a sentence instead of a list, and on a phone everything under them would move up.
    const servers = rights?.has("mcp_servers.view") && inTime(queryClient, mcpServersQuery(org));
    const keys = rights?.has("provider_credentials.view") && inTime(queryClient, orgCredentialsQuery(org));
    void Promise.allSettled([import("@logicplanes/kaeso-ui/charts/sparkline")]);
    // The retiring-models warning sits above the figures, so the page waits for this short list: arriving after the first
    // frame, it pushed everything under it down. What's new decides whether the release banner stands above it, and the
    // number of projects, and of those with spend, how the figures
    // stand beside their list, so it waits for those and for the figures' code. The layout route waits for the providers
    // meanwhile, so none of them costs an extra trip.
    await Promise.allSettled([HomeFigures.preload(), queryClient.prefetchQuery(orgRetirementsQuery(org)), news, projects, spend, servers, keys]);
    if (queryClient.getQueryData(orgRetirementsQuery(org).queryKey)?.data.length) await Promise.allSettled([RetiringProjects.preload()]);
  },
  component: Overview,
});

function Overview() {
  return <OrgOverviewPage org={Route.useParams().org} search={Route.useSearch()} />;
}
