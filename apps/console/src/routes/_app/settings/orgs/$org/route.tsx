import { createFileRoute, Outlet } from "@tanstack/react-router";
import { prefetchOrgSettingsPage } from "~/api/queries/settings-prefetch";
import { sessionQuery } from "~/auth/session";
import { OrgProviderMarks } from "~/kaeso/provider-marks";
import { readLast, writeLast } from "~/shell/last";
import { RouteError } from "~/shell/route-error";

export const Route = createFileRoute("/_app/settings/orgs/$org")({
  // Runs for every page under the layout, on a hover or touch of a link to one as well, so it starts that page's data.
  loader: async ({ context, params, location, preload }) => {
    const { memberships } = await context.queryClient.ensureQueryData(sessionQuery);
    // The settings around it stay this organization's, also on the pages of the account and the instance.
    if (!preload && readLast()?.org !== params.org && memberships.some((m) => m.org_id === params.org)) writeLast({ org: params.org });
    prefetchOrgSettingsPage(context.queryClient, params.org, location.pathname, location.search);
    // Security and platform keys show allowed networks, split from their pages.
    if (/\/(security|platform-keys)$/.test(location.pathname)) void Promise.allSettled([import("~/kaeso/allowed-networks")]);
  },
  component: OrgSettingsLayout,
  errorComponent: RouteError,
});

function OrgSettingsLayout() {
  return (
    <OrgProviderMarks org={Route.useParams().org}>
      <Outlet />
    </OrgProviderMarks>
  );
}
