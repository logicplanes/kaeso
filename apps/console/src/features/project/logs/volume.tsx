import { useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, Skeleton, Swatch, Text, icons } from "@logicplanes/kaeso-ui";
import { formatNumber, formatPercent } from "@logicplanes/kaeso-ui/format";
import { logVolumeQuery, volumeFilter } from "~/api/queries/log-volume";
import type { LogFilters } from "~/api/queries/logs";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { Late } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";
import { Missing } from "~/shell/missing";
import { keepInProject, useLoading } from "~/shell/use-loading";
import { usePhone } from "~/shell/use-phone";
import { barLabels, barSpans } from "./volume-labels";

// The list comes first: the bars, whose code weighs as much as the list's own, are asked for once it is there.
const BarChart = lazyReady(() => import("@logicplanes/kaeso-ui/charts/bar").then((m) => m.BarChart));

const HEIGHT = 96;
const PHONE_HEIGHT = 104;
const LIVE_MS = 15_000;
// A phone draws no legend: the words that count the failures carry the mark of their bars.
const FAILED = <Swatch color="var(--k-danger)" />;

/** How many of the listed requests came when, and how many failed. */
export function LogVolume({
  org,
  project,
  filters,
  live,
  listed,
  none,
  onFailed,
}: {
  org: string;
  project: string;
  filters: LogFilters;
  live: boolean;
  /** Whether the requests under it are there, or can't be. */
  listed: boolean;
  /** Whether there is none in the range, as the list knows it, often before the counts are in. */
  none: boolean;
  onFailed: () => void;
}) {
  const section = useRef<HTMLElement>(null);
  const phone = usePhone();
  const [view, setView] = useState<"chart" | "table">("chart");
  const [drawn, setDrawn] = useState(listed);
  if (listed && !drawn) setDrawn(true);
  const shown = useProjectRights(org, project).has("usage.view") && volumeFilter(filters) !== null;
  const volume = useQuery({
    ...logVolumeQuery(org, project, filters),
    enabled: shown,
    placeholderData: keepInProject(org, project),
    meta: { quiet: true },
    ...(live ? { refetchInterval: LIVE_MS } : {}),
  });
  const loading = useLoading(volume);
  // A phone has no room for a chart of nothing above the sentence that says so.
  if (!shown || volume.isError || volume.data === null || (phone && (none || volume.data?.requests === 0))) return null;
  const v = loading ? undefined : volume.data;
  const bars = { buckets: v?.buckets ?? [], size: v?.size ?? 0 };
  const ongoing = v?.ongoing ?? !filters.to;
  const room = (
    <div aria-hidden className="flex">
      {/* As high as the chart with its legend, which a phone doesn't draw. */}
      <div className={phone ? "mt-64 mb-40" : "mt-96 mb-36"} />
    </div>
  );
  return (
    <section
      ref={section}
      tabIndex={-1}
      aria-label={t("logs.volume.title", "Requests over time")}
      className="mx-36 mt-8 mb-16 max-sm:mx-16 max-sm:mt-4 max-sm:mb-8"
    >
      <div className="flex items-center gap-12">
        {v ? (
          <>
            {phone && filters.failed === true && FAILED}
            <Text weight="medium" tabular className="shrink-0">
              {t("logs.volume.requests", "{count, plural, one {# request} other {{formatted} requests}}", {
                count: v.requests,
                formatted: formatNumber(v.requests),
              })}
            </Text>
            <Button
              size="xs"
              variant="quiet"
              data-prints=""
              onClick={() => {
                // The button leaves once only failures are listed; the keyboard stays here.
                section.current?.focus();
                onFailed();
              }}
              // Out of sight it only keeps the row's height.
              {...(v.errors > 0 && filters.failed === undefined ? {} : { className: "invisible w-0 overflow-hidden", "aria-hidden": true, tabIndex: -1 })}
            >
              <span className="inline-flex items-center gap-6">
                {phone && FAILED}
                {t("logs.volume.failedShare", "{count} failed · {share}", {
                  count: formatNumber(v.errors),
                  share: formatPercent(v.requests ? v.errors / v.requests : 0),
                })}
              </span>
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
        {phone && (
          <Button
            size="sm"
            variant="quiet"
            icon={view === "chart" ? icons.list : icons.chart}
            aria-label={view === "chart" ? t("kaeso.home.viewTable", "View as table") : t("kaeso.home.viewChart", "View as chart")}
            disabled={!v || v.requests === 0}
            onClick={() => setView(view === "chart" ? "table" : "chart")}
            className="-mr-8 ml-auto"
          />
        )}
      </div>
      <div className="mt-8 max-sm:mt-0">
        {drawn ? (
          <Late quiet fallback={room} failed={(again) => <Missing size="sm" again={again} />}>
            <BarChart
              aria-label={t("logs.volume.title", "Requests over time")}
              layout="stacked"
              height={phone ? PHONE_HEIGHT : HEIGHT}
              {...(phone ? { view, hideLegend: true } : {})}
              categories={barSpans(bars)}
              axisLabels={barLabels(bars)}
              series={[
                // A list of only failures, or of none, has no other bars to tell apart.
                { id: "ok", label: t("logs.volume.succeeded", "Succeeded"), color: "var(--k-viz-1)", values: bars.buckets.map((b) => b.requests - b.errors) },
                { id: "failed", label: t("logs.volume.failed", "Failed"), color: "var(--k-danger)", values: bars.buckets.map((b) => b.errors) },
              ].filter((s) => filters.failed === undefined || (s.id === "failed") === filters.failed)}
              formatValue={formatNumber}
              partial={{ last: ongoing, ongoing }}
              loading={loading}
            />
          </Late>
        ) : (
          room
        )}
      </div>
    </section>
  );
}
