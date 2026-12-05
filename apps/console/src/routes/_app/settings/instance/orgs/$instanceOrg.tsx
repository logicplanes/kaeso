import { createFileRoute } from "@tanstack/react-router";
import { instanceOrgQuery } from "~/api/queries/instance";
import { InstanceOrgPage } from "~/features/instance/org-page";

// Not `$org`: the shell reads `org` as the person's current organization, and an instance admin looks at any organization here.
export const Route = createFileRoute("/_app/settings/instance/orgs/$instanceOrg")({
  // The organization's name is the page's title and its state decides the header's action, so both are in before the first frame.
  loader: ({ context, params }) => context.queryClient.prefetchQuery(instanceOrgQuery(params.instanceOrg)),
  component: Org,
});

function Org() {
  return <InstanceOrgPage org={Route.useParams().instanceOrg} />;
}
