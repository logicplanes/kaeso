import { MetricTabs, type Change } from "@logicplanes/kaeso-ui";
import { formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { UsageRow } from "~/api/generated/types";
import type { Money } from "~/format/currency";
import { dayLabel, shiftDay } from "~/format/period";
import { t } from "~/i18n";
import { totals } from "~/kaeso/usage-panels";
import { usePhone } from "~/shell/use-phone";
import { asChange, changeSoFar, formatTotal, METRICS, type MetricId } from "./metrics";

type Buckets = { row: UsageRow | undefined }[];

/** What a period's figures are held against: the one before, and the `first` day anything was used. */
export interface Against {
  days: Buckets;
  earlier: Buckets;
  from: string;
  to: string;
  before: { from: string; to: string };
  /** By day up to today, which still runs, so it and the day it would be held against stay out of every change. */
  live: boolean;
  first: string;
}

// A count in full while it is short enough to read at a glance.
export const short = (n: number) => (n < 100_000 ? formatNumber(n) : formatTokens(n));

function comparison({ from, to, before, live }: Against): string {
  const span = (a: string, b: string) => t("kaeso.home.span", "{from} to {to}", { from: dayLabel(a), to: dayLabel(b) });
  return live
    ? t("kaeso.home.changeAbout", "{days} against {before}: whole days only, without today", {
        days: span(from, shiftDay(to, -1)),
        before: span(before.from, shiftDay(before.to, -1)),
      })
    : t("kaeso.home.changeAgainst", "{days} against {before}", { days: span(from, to), before: span(before.from, before.to) });
}

/** A figure's change, and what it is held against or why it has none. */
export function figureChange(id: MetricId, against: Against | undefined, used: boolean): { change?: Change | undefined; about?: string | undefined } {
  if (!against) return {};
  if (against.first >= against.before.from) return { about: used ? t("kaeso.home.tooNew", "Too new to compare") : undefined };
  const change = asChange(id, changeSoFar(id, against.days, against.earlier, against.live));
  return { change, about: change && comparison(against) };
}

/** A period's figures, each a tab that charts it, with its change and what stands behind it: on the overviews and in Analytics. */
export function Figures<Id extends MetricId>({
  ids,
  rows,
  money,
  against,
  note,
  loading,
  failed,
  controls,
  value,
  onChange,
}: {
  ids: Id[];
  rows: UsageRow[];
  money: Money;
  against: Against | undefined;
  /** What stands beside every figure that has nothing of its own to say. */
  note?: string | undefined;
  loading: boolean;
  failed: boolean;
  controls: string;
  value: Id;
  onChange: (id: Id) => void;
}) {
  const phone = usePhone();
  const s = totals(rows);
  const cost = s.cost ?? "0";
  // Half a phone has room for ten figures at most, and a figure cut short would read as another one.
  const amount = (id: Id) => {
    if (phone && id === "requests" && s.requests >= 10_000_000) return formatTokens(s.requests);
    if (id === "cost") return phone && Number(cost) >= 100_000 ? money.format(cost, { decimals: 0 }) : money.period(cost);
    return formatTotal(id, rows, money);
  };
  const detail: Partial<Record<MetricId, string>> = {
    ...(s.unpriced ? { cost: t("kaeso.home.unpriced", "{count} without a price", { count: short(s.unpriced) }) } : {}),
    ...(s.errors ? { errors: t("kaeso.home.failed", "{count} failed", { count: short(s.errors) }) } : {}),
  };
  return (
    <MetricTabs
      figures
      aria-label={t("kaeso.overview.metric", "Metric to chart")}
      controls={controls}
      loading={loading}
      value={value}
      onValueChange={(v) => onChange(v as Id)}
      items={ids.map((id) => {
        const label = METRICS[id].label();
        const trendColor = METRICS[id].color;
        if (failed) return { id, label, trendColor, value: "—" };
        return { id, label, trendColor, value: amount(id), detail: detail[id] ?? note, ...figureChange(id, against, s.requests > 0) };
      })}
    />
  );
}
