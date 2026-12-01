import { createFileRoute } from "@tanstack/react-router";
import { OrgLimitsPage } from "~/features/org/limits-page";

export const Route = createFileRoute("/_app/settings/orgs/$org/limits")({ component: OrgLimits });

function OrgLimits() {
  return <OrgLimitsPage org={Route.useParams().org} />;
}
