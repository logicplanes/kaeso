import { useQuery } from "@tanstack/react-query";
import { AppFrame, Dashboard } from "@logicplanes/kaeso-ui";
import { limitsQuery, monthSpendBudget } from "~/api/queries/limits";
import { latestLogsQuery } from "~/api/queries/latest-logs";
import { useProjectRights } from "~/auth/rights";
import { useRequestLogs } from "~/auth/session";
import { t } from "~/i18n";
import { Late } from "~/shell/late";
import { Missing } from "~/shell/missing";
import { GlancePending } from "~/kaeso/overview/glance-pending";
import { useHome } from "~/kaeso/overview/home";
import type { HomeSearch } from "~/kaeso/overview/home-search";
import type { FiguresLayout } from "~/kaeso/overview/home-figures";
import { HomeChart, PeriodSwitch } from "~/kaeso/overview/home-parts";
import { ProjectHeader } from "~/shell/project-header";
import { projectPath } from "~/shell/pages";
import { useBar } from "~/shell/use-phone";
import { HomeFigures, Limit, ProjectGlance, ProjectStep, ShareCard } from "./overview-parts";

export function OverviewPage({ org, project, search }: { org: string; project: string; search: HomeSearch }) {
  const rights = useProjectRights(org, project);
  const bar = useBar();
  const home = useHome(
    { org, project, canUsage: true, showCost: rights.has("costs.view"), ranks: rights.has("models.view"), analytics: `${projectPath(org, project)}/analytics` },
    search,
  );
  const limits = useQuery({ ...limitsQuery(org, project, { level: "project" }), enabled: rights.has("limits.view") });
  const spend = monthSpendBudget(limits.data);
  const logsOn = useRequestLogs() && rights.has("logs.metadata.view");
  // Without requests the newest ones are one sentence, as tall as a figure.
  const none = useQuery({ ...latestLogsQuery(org, project), enabled: logsOn }).data?.length === 0;
  const layout: FiguresLayout = home.showCost && none ? { side: "row" } : { side: "stack", below: home.showCost || none ? undefined : 120 };
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("project.overview.title", "Overview")}
        actions={
          <>
            {bar && <PeriodSwitch home={home} />}
            <Late>
              <ShareCard org={org} project={project} from={home.from} to={home.today} />
            </Late>
            {!bar && <PeriodSwitch home={home} />}
          </>
        }
      />
      <AppFrame.Body padding="cards">
        <Dashboard aria-label={t("project.home.label", "This project at a glance")} columns={3} surface="cards" busy={home.refreshing} headingLevel={2}>
          <HomeChart
            home={home}
            unused={(chart) => (
              <ProjectStep org={org} project={project} never={home.never}>
                {chart}
              </ProjectStep>
            )}
          />
          <Late quiet failed={(again) => <Missing cell again={again} />}>
            <HomeFigures
              home={home}
              layout={layout}
              monthExtra={
                spend && (
                  <Late>
                    <Limit limit={spend} inMonth href={`${projectPath(org, project)}/limits`} />
                  </Late>
                )
              }
            />
          </Late>
          <Late quiet fallback={<GlancePending className="@dashboard-3:col-span-2" />} failed={(again) => <Missing cell again={again} />}>
            <ProjectGlance org={org} project={project} home={home} narrow={layout.side === "row"} latest={spend && home.showCost ? 7 : 5} />
          </Late>
        </Dashboard>
      </AppFrame.Body>
    </>
  );
}
