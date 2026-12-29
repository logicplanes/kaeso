import type { SplitBy } from "~/api/queries/usage-split";
import { useProjectRights } from "~/auth/rights";
import { useRequestLogs } from "~/auth/session";
import { t } from "~/i18n";
import type { BoardSearch } from "~/kaeso/analytics/address";
import { UsageBoard } from "~/kaeso/analytics/usage-board";
import { projectPath } from "~/shell/pages";
import { ProjectHeader } from "~/shell/project-header";

export function AnalyticsPage({ org, project, by, search }: { org: string; project: string; by: SplitBy; search: BoardSearch }) {
  const rights = useProjectRights(org, project);
  const logs = useRequestLogs();
  return (
    <UsageBoard
      org={org}
      project={project}
      by={by}
      search={search}
      showCost={rights.has("costs.view")}
      seesSources={rights.has("sources.view")}
      seesLog={logs && rights.has("logs.metadata.view")}
      tools={rights.has("tools.view") ? `${projectPath(org, project)}/tools` : undefined}
      header={(parts) => <ProjectHeader org={org} project={project} page={t("project.analytics.title", "Analytics")} {...parts} />}
    />
  );
}
