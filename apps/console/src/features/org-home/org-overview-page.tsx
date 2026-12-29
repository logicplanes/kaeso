import { AppFrame } from "@logicplanes/kaeso-ui";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { TodayNow } from "~/kaeso/overview/today-now";
import { OrgHeader } from "~/shell/org-header";
import { Late } from "~/shell/late";
import { Missing } from "~/shell/missing";
import { ReleaseBanner, TodayBoard } from "./org-overview-parts";
import { ReleaseBannerPending } from "./release-banner-pending";

export function OrgOverviewPage({ org }: { org: string }) {
  return (
    <>
      <OrgHeader org={org} page={t("orgHome.overview", "Overview")} actions={<TodayNow org={org} />} />
      <AppFrame.Body>
        <Late quiet onlyMissing failed={(again) => <Missing again={again} />}>
          <TodayBoard
            org={org}
            showCost={useOrgRights(org).has("costs.org.view")}
            before={
              <Late fallback={<ReleaseBannerPending />}>
                <ReleaseBanner />
              </Late>
            }
          />
        </Late>
      </AppFrame.Body>
    </>
  );
}
