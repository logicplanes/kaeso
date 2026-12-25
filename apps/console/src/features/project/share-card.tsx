import { useProjectRights } from "~/auth/rights";
import { ShareButton } from "~/kaeso/share-button";

export function ShareCard({ org, project, from, to }: { org: string; project: string; from: string; to: string }) {
  const rights = useProjectRights(org, project);
  return <ShareButton quiet org={org} target={{ kind: "project_card", project, from, to, costs: rights.has("costs.view") }} />;
}
