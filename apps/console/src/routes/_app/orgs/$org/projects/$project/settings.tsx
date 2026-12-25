import { createFileRoute } from "@tanstack/react-router";
import { projectGuardrailsQuery } from "~/api/queries/guardrails";
import { orgQuery } from "~/api/queries/orgs";
import { orgProjectsQuery } from "~/api/queries/projects";
import {
  modelLifecycleQuery,
  projectLogSettingsQuery,
  projectResponseCacheQuery,
  projectSearchCapQuery,
  projectStoredResponsesQuery,
  projectUsageCostQuery,
} from "~/api/queries/project-settings";
import { loadedProjectRights } from "~/auth/rights";
import { sessionQuery } from "~/auth/session";
import { ProjectSettingsPage } from "~/features/project/settings/project-settings-page";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/settings")({
  // Each section of the page reads its own setting; these are the sections the page shows with the person's rights.
  loader: async ({ context: { queryClient }, params: { org, project } }) => {
    const rights = loadedProjectRights(queryClient, org, project);
    if (queryClient.getQueryData(sessionQuery.queryKey)?.request_logs) void queryClient.prefetchQuery(projectLogSettingsQuery(org, project));
    if (rights.has("security.key_policy.project.manage")) void queryClient.prefetchQuery(orgQuery(org));
    void queryClient.prefetchQuery(projectResponseCacheQuery(org, project));
    void queryClient.prefetchQuery(projectGuardrailsQuery(org, project));
    void queryClient.prefetchQuery(projectStoredResponsesQuery(org, project));
    void queryClient.prefetchQuery(projectUsageCostQuery(org, project));
    if (rights.has("limits.view")) void queryClient.prefetchQuery(projectSearchCapQuery(org, project));
    if (rights.has("models.view")) void queryClient.prefetchQuery(modelLifecycleQuery(org, project));
    void Promise.allSettled([import("~/kaeso/allowed-networks")]);
    // The picture's colour is given out among all of the organization's projects; coming later, it would change on the page.
    await queryClient.ensureQueryData(orgProjectsQuery(org)).catch(() => undefined);
  },
  component: ProjectSettings,
});

function ProjectSettings() {
  const { org, project } = Route.useParams();
  return <ProjectSettingsPage org={org} project={project} />;
}
