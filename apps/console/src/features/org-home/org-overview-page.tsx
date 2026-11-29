import { Suspense } from "react";
import { useQuery } from "@tanstack/react-query";
import { AppFrame, Button } from "@logicplanes/kaeso-ui";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { HomeMetrics } from "~/kaeso/overview/home-parts";
import { OrgHeader } from "~/shell/org-header";
import { orgPath } from "~/shell/pages";
import { CostByProject, NewModels, OrgGlance, ReleaseBanner, RetiringProjects } from "./org-overview-parts";
import { ReleaseBannerPending } from "./release-banner-pending";

export function OrgOverviewPage({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const canUsage = rights.has("usage.org.view");
  const showCost = rights.has("costs.org.view");
  const projects = useQuery(orgProjectsQuery(org, true));
  const first = projects.data?.find((p) => !p.archived_at);
  return (
    <>
      <OrgHeader
        org={org}
        page={t("orgHome.overview", "Overview")}
        actions={
          canUsage && (
            <Button size="sm" href={`${orgPath(org)}/analytics`}>
              {t("project.home.openAnalytics", "Open analytics")}
            </Button>
          )
        }
      />
      <AppFrame.Body padding="page">
        <div className="flex flex-col">
          <div className="mb-48 flex flex-col gap-24 empty:hidden">
            <Suspense fallback={<ReleaseBannerPending />}>
              <ReleaseBanner />
            </Suspense>
            <Suspense fallback={null}>
              <RetiringProjects org={org} />
            </Suspense>
          </div>
          <div>
            <HomeMetrics
              org={org}
              canUsage={canUsage}
              showCost={showCost}
              analytics={`${orgPath(org)}/analytics`}
              monthExtra={
                showCost ? (
                  <Suspense fallback={null}>
                    <CostByProject org={org} />
                  </Suspense>
                ) : undefined
              }
            />
          </div>
          <Suspense fallback={null}>
            <OrgGlance org={org} />
            {first && <NewModels org={org} project={first.id} projectName={first.name} />}
          </Suspense>
        </div>
      </AppFrame.Body>
    </>
  );
}
