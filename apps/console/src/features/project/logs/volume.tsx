import { useRef } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, Skeleton, Text } from "@logicplanes/kaeso-ui";
import { BarChart } from "@logicplanes/kaeso-ui/charts/bar";
import { formatNumber, formatPercent } from "@logicplanes/kaeso-ui/format";
import { logVolumeQuery, volumeFilter } from "~/api/queries/log-volume";
import type { LogFilters } from "~/api/queries/logs";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { barLabels, barSpans } from "./volume-labels";

const HEIGHT = 96;
const LIVE_MS = 15_000;

/** How many of the listed requests came when, and how many failed. */
export function LogVolume({
  org,
  project,
  filters,
  live,
  onFailed,
}: {
  org: string;
  project: string;
  filters: LogFilters;
  live: boolean;
  onFailed: () => void;
}) {
  const section = useRef<HTMLElement>(null);
  const shown = useProjectRights(org, project).has("usage.view") && volumeFilter(filters) !== null;
  const volume = useQuery({ ...logVolumeQuery(org, project, filters), enabled: shown, meta: { quiet: true }, ...(live ? { refetchInterval: LIVE_MS } : {}) });
  if (!shown || volume.isError || volume.data === null) return null;
  const v = volume.data;
  const bars = { buckets: v?.buckets ?? [], size: v?.size ?? 0 };
  const ongoing = v?.ongoing ?? !filters.to;
  return (
    <section ref={section} tabIndex={-1} aria-label={t("logs.volume.title", "Requests over time")} className="mx-36 mt-8 mb-16 max-sm:mx-28">
      <div className="flex items-center gap-12">
        {v ? (
          <>
            <Text weight="medium" tabular className="shrink-0">
              {t("logs.volume.requests", "{count, plural, one {# request} other {{formatted} requests}}", {
                count: v.requests,
                formatted: formatNumber(v.requests),
              })}
            </Text>
            <Button
              size="xs"
              variant="quiet"
              onClick={() => {
                // The button leaves once only failures are listed; the keyboard stays here.
                section.current?.focus();
                onFailed();
              }}
              {...(v.errors > 0 && filters.failed === undefined ? {} : { className: "invisible", "aria-hidden": true, tabIndex: -1 })}
            >
              {t("logs.volume.failedShare", "{count} failed · {share}", {
                count: formatNumber(v.errors),
                share: formatPercent(v.requests ? v.errors / v.requests : 0),
              })}
            </Button>
          </>
        ) : (
          <>
            <Skeleton shape="line" className="w-160" />
            <Button size="xs" variant="quiet" className="invisible" aria-hidden tabIndex={-1}>
              0
            </Button>
          </>
        )}
      </div>
      <div className="mt-8">
        <BarChart
          aria-label={t("logs.volume.title", "Requests over time")}
          layout="stacked"
          height={HEIGHT}
          categories={barSpans(bars)}
          axisLabels={barLabels(bars)}
          series={[
            // A list of only failures, or of none, has no other bars to tell apart.
            { id: "ok", label: t("logs.volume.succeeded", "Succeeded"), color: "var(--k-viz-1)", values: bars.buckets.map((b) => b.requests - b.errors) },
            { id: "failed", label: t("logs.volume.failed", "Failed"), color: "var(--k-danger)", values: bars.buckets.map((b) => b.errors) },
          ].filter((s) => filters.failed === undefined || (s.id === "failed") === filters.failed)}
          formatValue={formatNumber}
          partial={{ last: ongoing, ongoing }}
          loading={volume.isPending}
        />
      </div>
    </section>
  );
}
