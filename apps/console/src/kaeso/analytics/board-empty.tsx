import { Button, Empty } from "@logicplanes/kaeso-ui";
import { LOG_REACH, type SplitBy } from "~/api/queries/usage-split";
import { utcDay } from "~/format/period";
import { t } from "~/i18n";
import type { BoardSearch } from "./address";
import type { Measure } from "./measures";
import { amount, type SplitGroup } from "./split";
import { splitName } from "./words";

export interface BoardEmptyProps {
  /** The split that doesn't reach back as far as the period. */
  far: SplitBy | undefined;
  measure: Measure;
  /** Whether there is nothing at all, not only nothing of this measure. */
  nothing: boolean;
  /** Whether the time before is shown in place of the period. */
  before: boolean;
  whole: SplitGroup | undefined;
  from: string;
  to: string;
  /** The first day that had any usage. */
  first: string | null | undefined;
  set: (next: BoardSearch) => void;
}

/** What stands in the board's place where it has nothing to show. */
export function BoardEmpty({ far, measure, nothing, before, whole, from, to, first, set }: BoardEmptyProps) {
  const requests = amount(before ? whole?.before : whole?.sum, "requests");
  if (far)
    return (
      <Empty
        title={t("kaeso.analytics.far", "{split} can be shown for up to {days} days", { split: splitName(far), days: LOG_REACH })}
        description={t("kaeso.analytics.farHint", "They are read from the request log, which isn't kept for longer.")}
        actions={
          <Button size="sm" onClick={() => set({ period: "90d", from: undefined, to: undefined, at: undefined })}>
            {t("kaeso.analytics.farAction", "Show the last 90 days")}
          </Button>
        }
      />
    );
  if (nothing && measure === "errors" && requests > 0)
    return (
      <Empty
        title={t("kaeso.analytics.noFailures", "No failures in this period")}
        description={t("kaeso.analytics.noFailuresHint", "Every request was answered.")}
      />
    );
  if (nothing) {
    // Another period shows more only where a day this one leaves out had usage.
    const longer = !!first && (first < from || to < utcDay(new Date()));
    return (
      <Empty
        title={t("kaeso.analytics.nothing", "Nothing in this period")}
        description={longer ? t("kaeso.analytics.nothingHint", "Choose a longer period to see more.") : undefined}
      />
    );
  }
  return (
    <Empty
      title={
        measure !== "cost"
          ? t("kaeso.analytics.noTokens", "No tokens in this period")
          : !before && whole?.unpriced
            ? t("kaeso.analytics.noKnownCost", "No price is known for these requests")
            : t("kaeso.analytics.noCost", "No cost in this period")
      }
      description={t("kaeso.analytics.noCostHint", "{count, plural, one {# request} other {# requests}} came through.", { count: requests })}
      actions={
        <Button size="sm" onClick={() => set({ metric: "requests" })}>
          {t("kaeso.analytics.showRequests", "Show requests")}
        </Button>
      }
    />
  );
}
