import { useQuery } from "@tanstack/react-query";
import { AppFrame, Dashboard } from "@logicplanes/kaeso-ui";
import { orgProjectsQuery } from "~/api/queries/projects";
import { monthByProjectQuery } from "~/api/queries/usage";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { GlancePending, LEAD_ROWS } from "~/kaeso/overview/glance-pending";
import { Missing } from "~/shell/missing";
import { useHome } from "~/kaeso/overview/home";
import type { HomeSearch } from "~/kaeso/overview/home-search";
import type { FiguresLayout } from "~/kaeso/overview/home-figures";
import { HomeChart, PeriodSwitch } from "~/kaeso/overview/home-parts";
import { OrgHeader } from "~/shell/org-header";
import { Late } from "~/shell/late";
import { orgPath } from "~/shell/pages";
import { CostByProject, HomeFigures, OrgGlance, OrgStep, ReleaseBanner, RetiringProjects } from "./org-overview-parts";
import { ReleaseBannerPending } from "./release-banner-pending";

const FEW = 3;

// A list of up to three projects is as tall as one figure, a longer one as tall as both, one above the other. `split` is
// a month's spend that several projects share, which is as tall as a list of three.
function orgLayout(projects: number | undefined, showCost: boolean, split: boolean): FiguresLayout {
  const few = projects !== undefined && projects <= FEW;
  if (projects === 1 && !split) return { side: showCost ? "row" : "stack" };
  if (!few) return { side: "stack", below: showCost ? undefined : 150 };
  return { side: showCost ? "row" : "stack", below: 96 };
}

export function OrgOverviewPage({ org, search }: { org: string; search: HomeSearch }) {
  const rights = useOrgRights(org);
  const canUsage = rights.has("usage.org.view");
  const showCost = rights.has("costs.org.view");
  const home = useHome({ org, canUsage, showCost, ranks: true, analytics: `${orgPath(org)}/analytics` }, search);
  const projects = useQuery(orgProjectsQuery(org, true));
  const count = projects.data?.filter((p) => !p.archived_at).length;
  const month = useQuery({ ...monthByProjectQuery(org, home.today), enabled: showCost, refetchInterval: 30_000 });
  const spenders = month.data?.filter((r) => Number(r.converted_cost ?? 0) > 0);
  // The route waits for this answer; where it is late, several projects may well share the spend, and where it failed none show.
  const split = showCost && (spenders ? spenders.length > 1 : !month.errorUpdateCount && projects.data?.length !== 1);
  const layout = orgLayout(count, showCost, split);
  return (
    <>
      <OrgHeader org={org} page={t("orgHome.overview", "Overview")} actions={canUsage && <PeriodSwitch home={home} />} />
      <AppFrame.Body padding="cards">
        <div className="flex flex-col gap-12">
          <Late fallback={<ReleaseBannerPending />}>
            <ReleaseBanner />
          </Late>
          <Late>
            <RetiringProjects org={org} />
          </Late>
          <Dashboard aria-label={t("orgHome.label", "This organization at a glance")} columns={3} surface="cards" busy={home.refreshing} headingLevel={2}>
            {canUsage && (
              <>
                <HomeChart
                  home={home}
                  unused={(chart) => (
                    <OrgStep org={org} never={home.never}>
                      {chart}
                    </OrgStep>
                  )}
                />
                <Late quiet failed={(again) => <Missing cell again={again} />}>
                  <HomeFigures
                    home={home}
                    layout={layout}
                    monthExtra={
                      split && (
                        <Late>
                          <CostByProject org={org} spenders={spenders} />
                        </Late>
                      )
                    }
                  />
                </Late>
              </>
            )}
            <Late
              quiet
              failed={(again) => <Missing cell again={again} />}
              fallback={
                <GlancePending
                  rows={Math.min(LEAD_ROWS, count || LEAD_ROWS)}
                  className={!canUsage ? "col-span-full" : layout.side === "row" ? "@dashboard-3:col-span-1" : "@dashboard-3:col-span-2"}
                />
              }
            >
              <OrgGlance org={org} home={home} narrow={canUsage && layout.side === "row"} />
            </Late>
          </Dashboard>
        </div>
      </AppFrame.Body>
    </>
  );
}
