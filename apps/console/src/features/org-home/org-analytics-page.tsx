import { AppFrame, Empty, icons } from "@logicplanes/kaeso-ui";
import type { SplitBy } from "~/api/queries/usage-split";
import { useNeedsRight } from "~/auth/needs-right";
import { useOrgRights, useRequestLogs } from "~/auth/session";
import { t } from "~/i18n";
import type { BoardSearch } from "~/kaeso/analytics/address";
import { UsageBoard } from "~/kaeso/analytics/usage-board";
import { OrgHeader } from "~/shell/org-header";

export function OrgAnalyticsPage({ org, by, search }: { org: string; by: SplitBy; search: BoardSearch }) {
  const rights = useOrgRights(org);
  const needs = useNeedsRight(org);
  const logs = useRequestLogs();
  const page = t("orgHome.analytics", "Analytics");
  if (!rights.has("usage.org.view"))
    return (
      <>
        <OrgHeader org={org} page={page} />
        <AppFrame.Body padding="page">
          <Empty icon={icons.usage} title={t("orgHome.noUsage", "You can't see this organization's usage")} description={needs("usage.org.view")} />
        </AppFrame.Body>
      </>
    );
  return (
    <UsageBoard
      org={org}
      by={by}
      search={search}
      showCost={rights.has("costs.org.view")}
      seesSources
      seesLog={logs}
      tools={rights.has("mcp_servers.view") ? `/orgs/${org}/mcp-servers` : undefined}
      header={(parts) => <OrgHeader org={org} page={page} {...parts} />}
    />
  );
}
