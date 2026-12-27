import { useEffect, useRef, type ReactNode } from "react";
import { TimeseriesChart } from "@logicplanes/kaeso-ui";
import { useFormatters } from "@logicplanes/kaeso-ui/i18n";
import { usageSeries } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";
import { AsTable, Labelled } from "~/lib/chart-states";

const series = usageSeries();
function useMoney() {
  const { formatUSD } = useFormatters();
  return (v: number) => formatUSD(v.toFixed(2));
}

const day = (offset: number) => new Date(Date.UTC(2026, 9, 6 + offset, 0, 0));
const days = (values: number[]) => values.map((v, i) => ({ t: day(i + 7 - values.length), v }));
const now = days([3265, 3280, 3322, 3160, 3274, 3470, 4448, 3302, 3118, 3307, 3266, 3140, 2921, 1204]);
const before = days([3070, 3118, 3207, 3081, 2966, 3120, 4465, 3164, 3275, 3166, 5392, 3377, 3081, 4438]);
const requests = [{ id: "requests", label: "This period", color: "var(--k-viz-1)", points: now }];
const compared = [...requests, { id: "before", label: "Previous 14 days", color: "var(--k-text-tertiary)", dashed: true, points: before }];
const daily = { timeZone: "UTC", tickAt: "points", height: 200 } as const;

export const meta = {
  title: "TimeseriesChart",
  description: "Shows how something went over time, such as requests, cost or failures, by the hour, the day or the month.",
  group: "Charts and numbers",
  entry: "charts",
  import: "TimeseriesChart",
  keyboard: [
    ["Tab", "Moves to the plot and shows the newest point"],
    ["← →", "Moves the crosshair and tooltip a point at a time"],
    ["Home End", "Jumps to the first or last point"],
    ["Escape", "Hides the crosshair"],
  ],
  a11y: [
    "A hidden data table carries every value; “View as table” shows it.",
    "The plot is one tab stop: the arrow keys move the crosshair and tooltip, and each point's values are announced politely.",
    "Series keep their color in every chart for the session.",
    "Legend pills toggle series and are buttons with aria-pressed.",
  ],
  instead: [
    { when: "Separate periods or things to compare, side by side", use: "bar-chart" },
    { when: "Only the course, beside a figure or in a row", use: "sparkline" },
    { when: "The figure itself, with its chart under it", use: "dashboard" },
    { when: "How much of a limit is used right now", use: "meter" },
  ],
};
export const examples = [
  { id: "requests", title: "Requests per day", fn: "Requests", minHeight: 320 },
  { id: "budget", title: "Under a daily budget", fn: "Budget", minHeight: 280 },
];
export function Requests() {
  const { formatNumber } = useFormatters();
  return (
    <div className="w-full">
      <TimeseriesChart
        aria-label="Requests per day"
        kind="area"
        series={compared}
        shares={false}
        timeZone="UTC"
        tickAt="points"
        formatAxis={formatNumber}
        partial={{ ongoing: true }}
      />
    </div>
  );
}
export function Budget() {
  const money = useMoney();
  return (
    <div className="w-full">
      <TimeseriesChart
        aria-label="Spend, last 30 days"
        kind="area"
        series={series.slice(0, 1)}
        formatValue={money}
        threshold={{ value: 9, label: "Daily budget $9.00" }}
      />
    </div>
  );
}

export const kinds = [
  { name: "An area", says: "for one thing on its own", fn: "OneThing", wide: true },
  { name: "Lines", says: "for several things beside each other", fn: "Lines", wide: true },
  { name: "Stacked", says: "for parts that add up to one total", fn: "Stacked", wide: true },
  { name: "Values inside", says: "where there is little width, as on a phone", fn: "Inside" },
];
export const conditions = [
  { name: "Today still counting", fn: "SoFar" },
  { name: "Every value zero", fn: "Zero" },
  { name: "A single point", fn: "One" },
  { name: "Below zero", fn: "Below" },
  { name: "Nothing in the period", fn: "Nothing" },
  { name: "Loading", fn: "Loading" },
  { name: "Failed", fn: "Failed" },
];
export function OneThing() {
  return (
    <div className="w-full">
      <TimeseriesChart aria-label="Requests per day, one series" kind="area" series={requests} {...daily} />
    </div>
  );
}
export function Lines() {
  const money = useMoney();
  return (
    <div className="w-full">
      <TimeseriesChart aria-label="Spend per model, last 30 days" series={series} formatValue={money} height={200} />
    </div>
  );
}
export function Stacked() {
  const money = useMoney();
  return (
    <div className="w-full">
      <TimeseriesChart aria-label="Spend by model, stacked" kind="stacked" series={series} formatValue={money} height={200} />
    </div>
  );
}
export function Inside() {
  return (
    <div className="w-320 max-w-full">
      <TimeseriesChart aria-label="Requests per day, values inside" kind="area" axis="inside" series={requests} {...daily} />
    </div>
  );
}
const small = { timeZone: "UTC", tickAt: "points", height: 140 } as const;
export function SoFar() {
  return (
    <div className="w-320 max-w-full">
      <TimeseriesChart aria-label="Requests per day, today so far" kind="area" series={requests} partial={{ ongoing: true }} {...small} />
    </div>
  );
}
export function Zero() {
  return (
    <div className="w-320 max-w-full">
      <TimeseriesChart aria-label="Failed requests per day, none" series={quiet} {...small} />
    </div>
  );
}
export function One() {
  return (
    <div className="w-320 max-w-full">
      <TimeseriesChart aria-label="Requests on one day" series={one} {...small} />
    </div>
  );
}
export function Below() {
  const money = useMoney();
  return (
    <div className="w-320 max-w-full">
      <TimeseriesChart aria-label="Change of the credit per day" kind="area" series={net} formatValue={money} {...small} />
    </div>
  );
}
export function Nothing() {
  return (
    <div className="w-320 max-w-full">
      <TimeseriesChart aria-label="Requests per day, none" series={[{ ...requests[0]!, points: now.map((p) => ({ ...p, v: NaN })) }]} {...small} />
    </div>
  );
}
export function Loading() {
  return (
    <div className="w-320 max-w-full">
      <TimeseriesChart aria-label="Requests per day, loading" series={[]} loading {...small} />
    </div>
  );
}
export function Failed() {
  return (
    <div className="w-320 max-w-full">
      <TimeseriesChart aria-label="Requests per day, failed" series={requests} error onRetry={() => undefined} {...small} />
    </div>
  );
}
const week = usageSeries(7);
const net = [
  {
    id: "credits",
    label: "Credit balance change",
    points: [12.4, 8.1, -3, -6.5, 4.2, 9.8, 2.1].map((v, i) => ({ t: day(i), v })),
  },
];
const quiet = [{ id: "errors", label: "Errors", points: Array.from({ length: 7 }, (_, i) => ({ t: day(i), v: 0 })) }];
const one = [{ id: "requests", label: "Requests", points: [{ t: day(6), v: 4812 }] }];

function Hidden({ count, children }: { count: number; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const pills = ref.current?.querySelectorAll<HTMLButtonElement>("figure ul button");
    for (let i = 0; i < count; i++) pills?.[i]?.click();
  }, [count]);
  return <div ref={ref}>{children}</div>;
}

export function States() {
  const money = useMoney();
  return (
    <>
      <StateSection title="Highlighted: the crosshair, a dot on each line and the tooltip, as on hover or with the arrow keys">
        <div className="flex w-640 flex-col gap-40">
          <TimeseriesChart aria-label="Spend per model, a point highlighted" series={series} formatValue={money} highlight={20} />
          <TimeseriesChart aria-label="Spend by model, stacked, a point highlighted" kind="stacked" series={series} formatValue={money} highlight={8} />
        </div>
      </StateSection>
      <StateSection title="Edge cases: negative, zero, one point, empty, loading and error">
        <div className="grid w-640 grid-cols-2 gap-x-24 gap-y-40">
          <Labelled title="Negative values">
            <TimeseriesChart aria-label="Credit balance change per day" series={net} formatValue={money} height={200} />
          </Labelled>
          <Labelled title="Every value zero">
            <TimeseriesChart aria-label="Errors per day, none" series={quiet} height={200} />
          </Labelled>
          <Labelled title="One point">
            <TimeseriesChart aria-label="Requests today" series={one} height={200} />
          </Labelled>
          <Labelled title="No data">
            <TimeseriesChart aria-label="Spend, no data" series={[]} height={200} />
          </Labelled>
          <Labelled title="Loading, data on screen">
            <TimeseriesChart aria-label="Spend per model, refreshing" series={week} formatValue={money} height={200} loading />
          </Labelled>
          <Labelled title="Loading, nothing yet">
            <TimeseriesChart aria-label="Spend per model, loading" series={[]} height={200} loading />
          </Labelled>
          <Labelled title="Error with Try again">
            <TimeseriesChart aria-label="Spend, failed" series={week} height={200} error onRetry={() => undefined} />
          </Labelled>
          <Labelled title="Error without a retry">
            <TimeseriesChart aria-label="Spend, failed, no retry" series={week} height={200} error />
          </Labelled>
        </div>
      </StateSection>
      <StateSection title="Partial periods: today still counting, the first day cut short">
        <div className="flex w-640 flex-col gap-40">
          <TimeseriesChart aria-label="Spend per model, today so far" series={week} formatValue={money} partial={{ ongoing: true }} />
          <TimeseriesChart
            aria-label="Spend by model, stacked, first and last partial"
            kind="stacked"
            series={week}
            formatValue={money}
            partial={{ first: true, last: true }}
          />
        </div>
      </StateSection>
      <StateSection title="The last 7 days, a budget line, ticks at the points">
        <div className="flex w-640 flex-col gap-40">
          <TimeseriesChart aria-label="Spend per model, last 7 days" series={week} formatValue={money} />
          <TimeseriesChart
            aria-label="Spend, last 7 days, budget above the data"
            kind="area"
            series={week.slice(0, 1)}
            formatValue={money}
            threshold={{ value: 12, label: "Daily budget $12.00" }}
            hideLegend
          />
          <TimeseriesChart aria-label="Spend per model, a tick at each day" series={week} formatValue={money} tickAt="points" />
        </div>
      </StateSection>
      <StateSection title="Legend: a series hidden, every series hidden">
        <div className="flex w-640 flex-col gap-40">
          <Hidden count={1}>
            <TimeseriesChart aria-label="Spend per model, one hidden" series={week} formatValue={money} />
          </Hidden>
          <Hidden count={week.length}>
            <TimeseriesChart aria-label="Spend per model, all hidden" series={week} formatValue={money} height={200} />
          </Hidden>
        </div>
      </StateSection>
      <StateSection title="320px, highlighted, and as a table">
        <div className="grid w-640 grid-cols-2 gap-x-24 gap-y-40">
          <div className="w-320">
            <TimeseriesChart aria-label="Spend per model, 320px" series={series} formatValue={money} highlight={12} />
          </div>
          <div className="w-280">
            <AsTable>
              <TimeseriesChart aria-label="Spend per model, as a table" series={week} formatValue={money} />
            </AsTable>
          </div>
        </div>
      </StateSection>
    </>
  );
}
