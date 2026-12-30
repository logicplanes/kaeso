import { AppFrame } from "@logicplanes/kaeso-ui";
import { useProjectRights } from "~/auth/rights";
import { shiftDay } from "~/format/period";
import { dayKey } from "~/format/zone";
import { t } from "~/i18n";
import { Late } from "~/shell/late";
import { Missing } from "~/shell/missing";
import { ProjectHeader } from "~/shell/project-header";
import { ShareCard, TodayBoard } from "./overview-parts";

// The days a shared card of the project shows.
const SHARED_DAYS = 30;

export function OverviewPage({ org, project }: { org: string; project: string }) {
  const today = dayKey(new Date());
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("project.overview.title", "Overview")}
        actions={
          <Late>
            <ShareCard org={org} project={project} from={shiftDay(today, 1 - SHARED_DAYS)} to={today} />
          </Late>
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
