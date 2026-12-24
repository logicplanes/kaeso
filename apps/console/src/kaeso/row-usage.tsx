import { useQueries, useQuery } from "@tanstack/react-query";
import { Skeleton, Sparkline, Text } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { projectUsageQuery } from "~/api/queries/usage";
import { useProjectRights } from "~/auth/rights";
import { shiftDay, utcDay } from "~/format/period";
import { resolvePeriod } from "~/format/presets";
import { t } from "~/i18n";
import { useBelowDesktop, useBelowWide, usePhone } from "~/shell/use-phone";
import { UsageCost } from "./media-usage";
import { useOrgMoney } from "./org-money";
import { byBucket } from "./usage-panels";

// One request per row: beyond this many the rows below stay without a trend.
const TRENDS = 24;
const TREND_DAYS = 14;

/** What each key or model of a list did: its last two weeks as a line, and its requests and cost in 30 days. */
export function useRowUsage(org: string, project: string, by: "key" | "model", ids: readonly string[]) {
  const rights = useProjectRights(org, project);
  const seen = rights.has("usage.view");
  const costs = seen && rights.has("costs.view");
  const phone = usePhone();
  // Between a phone and a wide window the rows have room for one figure: the cost, or the requests without the right to see costs.
  const narrow = useBelowDesktop() && !phone;
  const counted = !narrow || !costs;
  // The line comes last: beside it, a narrower window would cut the ids short.
  const trended = !useBelowWide() && seen && !phone;
  const money = useOrgMoney(org);
  const { from, to } = resolvePeriod({});
  const usage = useQuery({ ...projectUsageQuery(org, project, from, to, by), enabled: seen, meta: { quiet: true } });
  const today = utcDay(new Date());
  const start = shiftDay(today, -(TREND_DAYS - 1));
  const used = new Set(usage.data?.filter((r) => r.requests > 0).map((r) => r.key));
  const drawn = trended ? ids.filter((id) => used.has(id)).slice(0, TRENDS) : [];
  const trends = useQueries({
    queries: drawn.map((id) => ({ ...projectUsageQuery(org, project, start, today, "day", { [by]: id }), retry: false, meta: { quiet: true } })),
  });
  // Figures that couldn't load leave a narrow window's one place to the rest of the row; a wide one keeps its columns.
  const shown = seen && !(narrow && usage.isLoadingError);
  const headings = shown && !phone && (
    <>
      {trended && <span className="w-96">{t("kaeso.rowUsage.trend", "Last 14 days")}</span>}
      {counted && <span className="w-96 text-right">{t("kaeso.rowUsage.requests", "Requests, 30 d")}</span>}
      {costs && <span className={narrow ? "w-80 text-right" : "w-96 text-right"}>{t("kaeso.rowUsage.cost", "Cost, 30 d")}</span>}
    </>
  );
  /** `line`: a model line, whose requests count for the model they went to unless a source reported the line's own name. */
  const cells = (id: string, name: string, line = false) => {
    if (!shown) return null;
    const row = usage.data?.find((r) => r.key === id);
    const cost = row ? <UsageCost row={row} money={money} /> : <Text tabular>{money.period("0")}</Text>;
    // Nothing to say, or not known: a dash keeps the other columns under their headings.
    if (usage.isLoadingError || (line && usage.isSuccess && !row)) {
      if (phone) return null;
      return (
        <>
          {trended && <span className="w-96" />}
          {counted && (
            <span className="flex w-96 justify-end">
              <Text tone="tertiary">—</Text>
            </span>
          )}
          {costs && (
            <span className={narrow ? "flex w-80 justify-end" : "flex w-96 justify-end"}>
              <Text tone="tertiary">—</Text>
            </span>
          )}
        </>
      );
    }
    if (phone) {
      if (usage.isPending) {
        return (
          <Text>
            <Skeleton shape="word" className="w-120" />
          </Text>
        );
      }
      return (
        <span className="flex min-w-0 items-baseline gap-8">
          {costs && cost}
          <Text variant="small" tone="secondary" tabular truncate>
            {row?.requests
              ? t("kaeso.rowUsage.requestsIn30Days", "{count, plural, one {# request in 30 days} other {{formatted} requests in 30 days}}", {
                  count: row.requests,
                  formatted: formatNumber(row.requests),
                })
              : t("kaeso.rowUsage.noRequests", "No requests in 30 days")}
          </Text>
        </span>
      );
    }
    const days = trends[drawn.indexOf(id)]?.data;
    return (
      <>
        {trended && (
          <span className="flex w-96 items-center">
            {!!days?.length && (
              <Sparkline
                fluid
                height={24}
                values={byBucket(days, start, today).map((d) => d.row?.requests ?? 0)}
                aria-label={t("kaeso.rowUsage.trendOf", "{name}: requests per day, the last 14 days", { name })}
              />
            )}
          </span>
        )}
        {counted && (
          <span className="flex w-96 justify-end">
            {usage.isPending ? (
              <Skeleton shape="word" className="w-40" />
            ) : (
              <Text tabular tone={row?.requests ? undefined : "tertiary"}>
                {formatNumber(row?.requests ?? 0)}
              </Text>
            )}
          </span>
        )}
        {costs && (
          <span className={narrow ? "flex w-80 justify-end" : "flex w-96 justify-end"}>
            {usage.isPending ? <Skeleton shape="word" className="w-40" /> : cost}
          </span>
        )}
      </>
    );
  };
  return { headings, cells, narrow: shown && narrow };
}
