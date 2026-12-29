import { AppFrame } from "@logicplanes/kaeso-ui";
import { useProjectRights } from "~/auth/rights";
import { shiftDay, utcDay } from "~/format/period";
import { t } from "~/i18n";
import { TodayNow } from "~/kaeso/overview/today-now";
import { Late } from "~/shell/late";
import { Missing } from "~/shell/missing";
import { ProjectHeader } from "~/shell/project-header";
import { ShareCard, TodayBoard } from "./overview-parts";

// The days a shared card of the project shows.
const SHARED_DAYS = 30;

export function OverviewPage({ org, project }: { org: string; project: string }) {
  const today = utcDay(new Date());
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("project.overview.title", "Overview")}
        actions={
          <>
            <TodayNow org={org} project={project} />
            <Late>
              <ShareCard org={org} project={project} from={shiftDay(today, 1 - SHARED_DAYS)} to={today} />
            </Late>
          </>
        }
      />
      <AppFrame.Body>
        <Late quiet onlyMissing failed={(again) => <Missing again={again} />}>
          <TodayBoard org={org} project={project} showCost={useProjectRights(org, project).has("costs.view")} />
        </Late>
      </AppFrame.Body>
    </>
  );
}
