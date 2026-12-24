import { DashboardCell, RankList } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

export const LEAD_ROWS = 6;

/** The room of a glance's first list while its code loads, so the figures beside it keep their height. */
export function GlancePending({ className }: { className: string }) {
  return (
    <DashboardCell className={className} title={" "}>
      <RankList aria-label={t("kaeso.home.loading", "Loading")} items={[]} loading rows={LEAD_ROWS} onOpen={() => undefined} />
    </DashboardCell>
  );
}
