import { useState, type ReactNode } from "react";
import {
  Avatar,
  Button,
  Legend,
  Link,
  Meter,
  ModelLabel,
  ProviderBadge,
  RankList,
  Separator,
  SourceBadge,
  Tabs,
  Text,
  TimeseriesChart,
  icons,
  wholeShares,
} from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { SharedBreakdown, SharedLimit, SharedRow, SharedView } from "~/api/generated/types";
import { clientKind } from "~/format/clients";
import { moneyIn, type Money } from "~/format/currency";
import { joinClauses, limitKindLabel, windowLabel } from "~/format/labels";
import { limitAmount, limitUse } from "~/format/limit-use";
import { daysBetween, fullDayLabel, shiftDay, utcDay } from "~/format/period";
import { locale, t } from "~/i18n";
import { LimitFigure } from "~/kaeso/limit-figure";
import { METRICS, metricTotal, PREVIOUS, rankedBy, type MetricId } from "~/kaeso/overview/metrics";
import { useMinute } from "~/kaeso/use-minute";
import { usePhone } from "~/shell/use-phone";
import { useMediaQuery } from "@logicplanes/kaeso-ui/utils";
import {
  asUsage,
  breakdownsOf,
  breakdownTitle,
  changeOf,
  changeWords,
  leading,
  METRIC_WORDS,
  metricsOf,
  periodWords,
  providerNames,
  rowLabel,
  standsOut,
} from "./shared-view";

const ROWS = 5;

/**
 * What a shared link's page shows. The window that makes a link draws the same component small, so what somebody sees there is
 * what the other person gets.
 */
export function SharedBody({ v, picture, actions }: { v: SharedView; picture?: string | undefined; actions?: ReactNode }) {
  const phone = usePhone();
  return (
    <div className="shared-page">
      <header className="flex flex-col gap-32">
        <div className="flex items-center gap-12">
          {v.organization ? (
            <>
              <Avatar kind="org" size={32} name={v.organization} decorative {...(picture && v.organization_picture ? { src: picture } : {})} />
              <Text variant="body-lg" truncate className="min-w-0 flex-1">
                {v.organization}
              </Text>
            </>
          ) : (
            <span className="flex-1" />
          )}
          {actions && <div className="shared-screen flex shrink-0 items-center gap-4 foot:-mr-8">{actions}</div>}
        </div>
        <div className="flex flex-col gap-12">
          <Text as="h1" variant={phone ? "title-lg" : "display"}>
            {v.title}
          </Text>
          <Text as="p" variant="body-lg" weight="regular" tone="secondary">
            {v.kind === "budget" ? named(v) : [named(v), periodWords(v)].filter(Boolean).join("\u00a0· ")}
          </Text>
          <Freshness v={v} />
        </div>
      </header>
      {v.kind === "budget" ? <Budgets v={v} /> : <Usage v={v} phone={phone} />}
      <footer className="flex flex-col gap-16">
        <Separator />
        <div className="flex flex-wrap items-baseline justify-between gap-x-24 gap-y-8">
          <Text as="p" variant="small" tone="secondary" className="shared-screen min-w-0">
            {v.expires_at && t("kaeso.share.viewUntil", "You can view this page until {date}.", { date: formatDate(v.expires_at) })}
          </Text>
          {v.made_with_kaeso && (
            <Text variant="small" tone="secondary">
              <Link href="https://kaeso.app" variant="action" target="_blank" rel="noopener noreferrer">
                {t("kaeso.share.madeWith", "Made with Kaeso")}
              </Link>
            </Text>
          )}
        </div>
      </footer>
    </div>
  );
}

// What the title may leave out: the project or the member the numbers are about.
const named = (v: SharedView) => [v.project, v.member].filter((name) => name && !v.title.includes(name)).join("\u00a0· ");

/** How old the numbers are; on paper only that, for a sheet neither stays up to date nor is ever opened again. */
function Freshness({ v }: { v: SharedView }) {
  return (
    <Text as="p" variant="small" tone="tertiary">
      {t("kaeso.share.asOf", "As of {when}", { when: formatDate(v.as_of ?? v.created_at, { time: true }) })}
      <span className="shared-screen">
        {"\u00a0· "}
        {v.live ? t("kaeso.share.staysCurrent", "Up to date whenever it's opened") : t("kaeso.share.staysFixed", "These numbers no longer change")}
      </span>
    </Text>
  );
}

const total = (v: SharedView, id: MetricId, money: Money) =>
  METRICS[id].format(
    metricTotal(
      id,
      v.days.map((r) => asUsage(r, v.currency)),
    ),
    money,
  );

function Figure({ v, id, money }: { v: SharedView; id: MetricId; money: Money }) {
  const change = changeOf(v, id);
  return (
    <div className="flex min-w-0 flex-col gap-4">
      <Text variant="body" tone="secondary">
        {METRICS[id].label()}
      </Text>
      <Text variant="display" weight="medium" tabular>
        {total(v, id, money)}
      </Text>
      {change !== undefined && (
        <Text variant="small" tone="secondary">
          {changeWords(id, change, daysBetween(v.from, v.to).length)}
        </Text>
      )}
    </div>
  );
}

function Usage({ v, phone }: { v: SharedView; phone: boolean }) {
  const money = moneyIn(v.currency);
  const ids = metricsOf(v);
  const wanted = v.metric as MetricId;
  const first = ids.includes(wanted) ? wanted : leading(v)[0];
  const [chosen, setChosen] = useState<MetricId | null>(null);
  const metric = chosen && ids.includes(chosen) ? chosen : first;
  const said = standsOut(v, money);
  const providers = providerNames(v);
  const lists = breakdownsOf(v);
  // Two columns that don't wait for each other, so a short list leaves no hole; where they don't fit, one in the lists' own order.
  const narrow = useMediaQuery("(max-width: 767px)");
  if (v.days.every((r) => !r.requests))
    return (
      <Text as="p" variant="body-lg" weight="regular">
        {t("kaeso.share.nothingYet", "Nothing was used in this period.")}
      </Text>
    );
  return (
    <>
      <div className="flex flex-col gap-24">
        <div className="flex flex-wrap gap-x-40 gap-y-24 sm:gap-x-64">
          {leading(v).map((id) => (
            <Figure key={id} v={v} id={id} money={money} />
          ))}
        </div>
        {said.length > 0 && (
          <Text as="p" variant="body-lg" weight="regular" className="max-w-640">
            {said.join(locale() === "zh-CN" ? "" : " ")}
          </Text>
        )}
      </div>
      <Chart v={v} metric={metric} ids={ids} money={money} onMetric={setChosen} phone={phone} />
      <section className="flex flex-col gap-24">
        <Text as="h2" variant="title">
          {t("kaeso.share.breakdowns", "Where it went")}
        </Text>
        <div className="flex gap-48">
          {(narrow ? [lists] : [lists.filter((_, i) => i % 2 === 0), lists.filter((_, i) => i % 2 === 1)])
            .filter((column) => column.length > 0)
            .map((column, i) => (
              <div key={i} className="shared-lists flex min-w-0 flex-1 basis-0 flex-col gap-40">
                {column.map((b) => (
                  <Breakdown key={b.by} b={b} metric={metric} money={money} providers={providers} />
                ))}
              </div>
            ))}
        </div>
      </section>
    </>
  );
}

function Chart({
  v,
  metric,
  ids,
  money,
  onMetric,
  phone,
}: {
  v: SharedView;
  metric: MetricId;
  ids: MetricId[];
  money: Money;
  onMetric: (id: MetricId) => void;
  phone: boolean;
}) {
  const [view, setView] = useState<"chart" | "table">("chart");
  const m = METRICS[metric];
  const days = daysBetween(v.from, v.to);
  const of = (list: SharedRow[], day: string) => {
    const r = list.find((x) => x.key === day);
    return m.of(r && asUsage(r, v.currency));
  };
  const before = t("kaeso.share.before", "{days, plural, one {The day before} other {The # days before}}", { days: days.length });
  return (
    <section aria-label={t("kaeso.share.course", "Day by day")} className="shared-chart flex flex-col gap-12">
      <div className="flex min-w-0 flex-wrap items-center justify-between gap-x-24 gap-y-8">
        <Tabs variant="pill" value={metric} onValueChange={(id) => onMetric(id as MetricId)} className="min-w-0 max-w-full">
          <Tabs.List aria-label={t("kaeso.share.metric", "Metric to chart")}>
            {ids.map((id) => (
              <Tabs.Tab key={id} value={id}>
                {METRICS[id].label()}
              </Tabs.Tab>
            ))}
          </Tabs.List>
        </Tabs>
        <div className="flex items-center gap-8">
          <Legend items={[{ id: "before", label: before, color: PREVIOUS, dashed: true }]} />
          <Button
            size="sm"
            variant="quiet"
            icon={view === "chart" ? icons.list : icons.chart}
            aria-label={view === "chart" ? t("kaeso.home.viewTable", "View as table") : t("kaeso.home.viewChart", "View as chart")}
            onClick={() => setView(view === "chart" ? "table" : "chart")}
          />
        </div>
      </div>
      <TimeseriesChart
        aria-label={m.label()}
        kind="area"
        height={phone ? 208 : 280}
        hideLegend
        view={view}
        shares={false}
        formatValue={(value) => m.format(value, money)}
        timeZone="UTC"
        tickAt="points"
        formatTime={(time: Date) => fullDayLabel(utcDay(time))}
        partial={{ ongoing: v.live }}
        series={[
          {
            id: metric,
            label: t("kaeso.share.thisPeriod", "This period"),
            color: METRICS.requests.color,
            points: days.map((d) => ({ t: d, v: of(v.days, d) })),
          },
          {
            id: `${metric}-before`,
            label: before,
            color: PREVIOUS,
            dashed: true,
            points: days.map((d) => ({ t: d, v: of(v.previous_days, shiftDay(d, -days.length)) })),
          },
        ]}
      />
      <Text as="p" variant="small" tone="secondary">
        {METRIC_WORDS[metric]()}
      </Text>
    </section>
  );
}

function Name({ by, r, providers }: { by: string; r: SharedRow; providers: Map<string, string> }) {
  const key = r.key ?? "";
  const label = rowLabel(by, r);
  if (by === "model" && key.includes("/")) {
    const [provider = "", ...rest] = key.split("/");
    const model = rest.join("/");
    const named = { provider, model, mark: true, providerName: providers.get(provider) ?? provider };
    // Its name alone, without the id beside it that apps call it by; one without a name goes by the id.
    return r.name ? (
      <>
        <ProviderBadge provider={provider} name={named.providerName} model={model} size="md" />
        <span className="min-w-0 truncate">{r.name}</span>
      </>
    ) : (
      <ModelLabel className="min-w-0" {...named} />
    );
  }
  return (
    <>
      {by === "provider" && <ProviderBadge provider={key} name={label} size="md" />}
      {by === "client" && <SourceBadge kind={clientKind(key)} size="md" decorative />}
      {by === "member" && r.name && <Avatar name={r.name} size={20} decorative />}
      <span className="min-w-0 truncate">{label}</span>
    </>
  );
}

function Breakdown({ b, metric, money, providers }: { b: SharedBreakdown; metric: MetricId; money: Money; providers: Map<string, string> }) {
  const [all, setAll] = useState(false);
  const m = METRICS[metric];
  const ranked = b.rows
    .map((r, place) => ({ r, place, value: m.rank(asUsage(r, money.code)) }))
    .filter((x) => x.value > 0)
    .sort((a, c) => c.value - a.value);
  const shares = wholeShares(ranked.map((x) => x.value));
  const title = breakdownTitle(b.by);
  const shown = all ? ranked : ranked.slice(0, ROWS);
  return (
    <section aria-label={title} className="flex min-w-0 flex-col gap-8">
      <div className="flex items-center justify-between gap-12">
        <Text as="h3" weight="medium">
          {title}
        </Text>
        {ranked.length > ROWS && (
          <span className="shared-screen foot:-mr-12">
            <Button size="sm" variant="quiet" aria-expanded={all} onClick={() => setAll(!all)}>
              {all ? t("kaeso.share.fewer", "Show fewer") : t("kaeso.share.all", "Show all {count}", { count: ranked.length })}
            </Button>
          </span>
        )}
      </div>
      <RankList
        aria-label={joinClauses(title, rankedBy("model", metric))}
        empty={t("kaeso.share.nothing", "Nothing in this period")}
        rows={1}
        items={shown.map(({ r, value, place }, i) => ({
          id: `${b.by}-${place}`,
          label: <Name by={b.by} r={r} providers={providers} />,
          value: m.formatRank(value, money),
          secondary: shares[i],
          share: value,
        }))}
      />
    </section>
  );
}

const CENTS = { decimals: 2 };

// A snapshot kept before windows had starts knows only UTC days and months.
function startOf(l: SharedLimit, end: number): number | undefined {
  if (l.window_start) return Date.parse(l.window_start);
  if (l.period !== "day" && l.period !== "month") return undefined;
  const start = new Date(end);
  if (l.period === "day") start.setUTCDate(start.getUTCDate() - 1);
  else start.setUTCMonth(start.getUTCMonth() - 1);
  return start.getTime();
}

/** Where a budget is heading at its pace so far: its use scaled to the whole window. */
export function forecast(l: SharedLimit, now: number): number | undefined {
  if (!l.used || !l.resets_at) return undefined;
  const end = Date.parse(l.resets_at);
  const start = startOf(l, end);
  if (start === undefined) return undefined;
  const elapsed = (now - start) / (end - start);
  return elapsed > 0 && elapsed <= 1 ? Number(l.used) / elapsed : undefined;
}

function limitName(l: SharedLimit): string {
  if (l.level === "project") return t("kaeso.share.project", "The project");
  if (l.name) return l.name;
  return l.level === "key"
    ? t("kaeso.share.keyNumber", "Key {n}", { n: Number(l.number) })
    : t("kaeso.share.memberNumber", "Member {n}", { n: Number(l.number) });
}

function Budgets({ v }: { v: SharedView }) {
  const now = useMinute();
  if (v.limits.length === 0) {
    return (
      <Text as="p" variant="body-lg" weight="regular">
        {t("kaeso.share.noLimits", "The project has no limits or budgets that this link shows.")}
      </Text>
    );
  }
  return (
    <div className="flex flex-col gap-40">
      {v.limits.map((l, i) => {
        const amount = Number(l.amount);
        const ahead = forecast(l, now);
        const use = limitUse(l, (values) => t("kaeso.share.usedOf", "{used} of {amount}", values), CENTS);
        return (
          <section key={i} aria-label={joinClauses(limitName(l), limitKindLabel(l.kind, l.measure))} className="flex flex-col gap-8">
            <Text as="h2" variant="title-sm">{`${limitName(l)}\u00a0· ${limitKindLabel(l.kind, l.measure)}`}</Text>
            <Meter
              value={Number(l.used) / amount}
              label={[windowLabel(l), sharedScope(l)].filter(Boolean).join(" · ")}
              valueLabel={<LimitFigure figure={use} />}
              valueText={use.exact}
              caption={
                ahead !== undefined
                  ? t("kaeso.share.forecast", "Heading for {amount} at this pace", {
                      amount: limitAmount(l.kind, ahead.toFixed(6), { ...CENTS, currency: l.currency }).short,
                    })
                  : l.hard
                    ? t("kaeso.share.hard", "Requests stop once it's used up")
                    : t("kaeso.share.soft", "Only alerts once it's used up")
              }
            />
          </section>
        );
      })}
    </div>
  );
}

// A shared link carries no names of an organization's own providers, so one of those shows by its id, a model as `provider/model`;
// a snapshot made before scopes held several entries has only `model`.
const sharedScope = (l: { model?: string | null; models?: string[]; providers?: string[] }): string =>
  new Intl.ListFormat(locale(), { type: "conjunction" }).format([...(l.providers ?? []), ...(l.models?.length ? l.models : l.model ? [l.model] : [])]);
