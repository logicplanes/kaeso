import { useState } from "react";
import {
  AboutHeader,
  Announcement,
  Badge,
  Button,
  CellInset,
  Dashboard,
  DashboardCell,
  Delta,
  Legend,
  MetricTabs,
  RankList,
  Readout,
  TimeseriesChart,
} from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Dashboard",
  description: "An overview's totals, charts and top lists on one surface split by hairlines; the totals are tabs that pick what the chart shows.",
  group: "Charts and numbers",
  entry: "dashboard",
  import: "Dashboard, DashboardCell, CellHeader, CellInset, MetricTabs, Readout, RankList, Legend",
};
export const examples = [{ id: "overview", title: "A project's overview", fn: "Overview" }];

const START = Date.UTC(2026, 9, 9);
const NOW = [
  1840, 1910, 2120, 1610, 1730, 1980, 1820, 1860, 1880, 1930, 1870, 1850, 1900, 4170, 1950, 2090, 2080, 2060, 2010, 1990, 1970, 1960, 2200, 2050, 1880, 1990,
  2010, 2060, 2030, 1460,
];
const BEFORE = NOW.map((v, i) => Math.round(v * 0.86 + ((i * 37) % 120) - 60));
const points = (values: number[]) => values.map((v, i) => ({ t: START + i * 86_400_000, v }));

const TABS = [
  {
    id: "requests",
    trendColor: "var(--k-viz-1)",
    label: "Requests",
    value: "59,415",
    change: { value: 0.17, better: "none" as const },
    detail: "vs. prior 30 days",
  },
  {
    id: "tokens",
    trendColor: "var(--k-viz-2)",
    label: "Tokens",
    value: "137.1M",
    change: { value: 0.19, better: "none" as const },
    detail: "vs. prior 30 days",
  },
  { id: "cost", trendColor: "var(--k-viz-3)", label: "Cost", value: "$62.19", change: { value: 0.18, better: "none" as const }, detail: "vs. prior 30 days" },
  {
    id: "errors",
    trendColor: "var(--k-viz-4)",
    label: "Error rate",
    value: "0.7%",
    change: { value: 0.23, better: "down" as const },
    detail: "vs. prior 30 days",
  },
];

const MODELS = [
  { id: "haiku", label: "Claude Haiku 5.5", value: "31,629", secondary: "53%", share: 0.53, change: { value: 0.21, better: "none" as const } },
  { id: "embed", label: "text-embedding-3-small", value: "13,043", secondary: "22%", share: 0.22, change: { value: -0.04, better: "none" as const } },
  { id: "sonnet", label: "Claude Sonnet 5.5", value: "8,007", secondary: "13%", share: 0.13, change: { value: 0.36, better: "none" as const } },
  { id: "mini", label: "GPT-5.4 mini", value: "4,655", secondary: "8%", share: 0.08, change: "New" },
];

export function Overview() {
  const [metric, setMetric] = useState("requests");
  return (
    <div className="w-full">
      <Dashboard aria-label="Usage in the period" headingLevel={2}>
        <MetricTabs aria-label="Metric to chart" items={TABS} value={metric} onValueChange={setMetric} controls="dashboard-chart" />
        <DashboardCell className="@dashboard-12:col-span-8" title="Requests per day, UTC">
          <CellInset grow>
            <Legend
              items={[
                { id: "now", label: "This period", color: "var(--k-viz-1)" },
                { id: "before", label: "Prior 30 days", color: "var(--k-text-tertiary)", dashed: true },
              ]}
            />
            <div id="dashboard-chart" className="mt-16">
              <TimeseriesChart
                aria-label="Requests per day"
                kind="area"
                hideLegend
                height={220}
                timeZone="UTC"
                series={[
                  { id: "now", label: "This period", color: "var(--k-viz-1)", points: points(NOW) },
                  { id: "before", label: "Prior 30 days", color: "var(--k-text-tertiary)", dashed: true, points: points(BEFORE) },
                ]}
              />
            </div>
          </CellInset>
        </DashboardCell>
        <DashboardCell className="@dashboard-12:col-span-4" title="Cache hit">
          <Readout value="48%" change={{ value: 0.005 }} detail="62.6M input tokens from cache" />
          <div className="mt-20 grid grid-cols-2">
            <Readout size="sm" label="November so far" value="$13.39" />
            <Readout size="sm" label="Forecast" value="$60.45" />
          </div>
        </DashboardCell>
        <DashboardCell className="@dashboard-12:col-span-12" title="Models by requests">
          <RankList aria-label="Models by requests" items={MODELS} onOpen={() => {}} />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}

function Figures({ count = TABS.length, loading }: { count?: number; loading?: boolean }) {
  const [metric, setMetric] = useState("requests");
  return (
    <MetricTabs
      figures
      aria-label="Metric to chart"
      items={TABS.slice(0, count).map(({ detail: _detail, ...tab }) => tab)}
      value={metric}
      onValueChange={setMetric}
      loading={loading}
    />
  );
}

export function States() {
  return (
    <>
      <StateSection title="Totals while they load, and an odd count on a narrow screen">
        <div className="flex w-560 flex-col gap-24">
          <Dashboard aria-label="Loading">
            <MetricTabs aria-label="Metric to chart" items={TABS} value="requests" onValueChange={() => {}} loading />
          </Dashboard>
          <Dashboard aria-label="Three totals">
            <MetricTabs aria-label="Metric to chart" items={TABS.slice(0, 3)} value="tokens" onValueChange={() => {}} />
          </Dashboard>
        </div>
      </StateSection>
      <StateSection title="Totals as tabs over the chart they pick, each a card of its own">
        <div className="flex w-full flex-col gap-24">
          <Dashboard aria-label="Totals as tabs" surface="cards" columns={3}>
            <DashboardCell className="col-span-full" title="Per day, UTC" lead={<Figures />}>
              <CellInset grow>
                <TimeseriesChart
                  aria-label="Requests per day"
                  kind="area"
                  hideLegend
                  height={200}
                  timeZone="UTC"
                  view="chart"
                  series={[{ id: "now", label: "This period", color: "var(--k-viz-1)", points: points(NOW) }]}
                />
              </CellInset>
            </DashboardCell>
          </Dashboard>
          <Dashboard aria-label="Totals while they load" surface="cards" columns={3}>
            <DashboardCell className="col-span-full" title="Per day, UTC" lead={<Figures loading />} />
          </Dashboard>
          <div className="w-400 max-w-full">
            <Dashboard aria-label="Three totals in a narrow card" surface="cards" columns={3}>
              <DashboardCell className="col-span-full" title="Per day, UTC" lead={<Figures count={3} />} />
            </Dashboard>
          </div>
        </div>
      </StateSection>
      <StateSection title="Rows: loading, plain, empty, failed">
        <div className="w-560">
          <Dashboard aria-label="Rows">
            <DashboardCell className="@dashboard-12:col-span-4" title="Loading">
              <RankList aria-label="Loading" items={[]} loading rows={3} />
            </DashboardCell>
            <DashboardCell className="@dashboard-12:col-span-4" title="Recent errors">
              <RankList aria-label="Recent errors" items={[{ id: "a", label: "Provider overloaded", secondary: "1 h ago" }]} />
            </DashboardCell>
            <DashboardCell className="@dashboard-12:col-span-4" title="Keys by requests">
              <RankList aria-label="Keys by requests" items={[]} empty="Nothing in this period" />
            </DashboardCell>
            <DashboardCell className="@dashboard-12:col-span-4" title="Models by requests">
              <RankList aria-label="Models by requests" items={[]} empty="Nothing in this period" error="Couldn't load the models" onRetry={() => {}} />
            </DashboardCell>
          </Dashboard>
        </div>
      </StateSection>
      <StateSection title="News: a release in its own hue, two hues, and a pre-release as one slim row">
        <div className="flex w-full flex-col gap-24">
          {[258, 45].map((hue) => (
            <Dashboard key={hue} aria-label="News">
              <Announcement
                className="col-span-full"
                eyebrow="New release"
                title="Kaeso 3.1.0"
                description="Every project keeps one colour in the sidebar, the spend bar and every chart, and the overview leads with the release this install runs."
                actions={<Button size="sm">Read what's new</Button>}
                accent={hue}
                onDismiss={() => {}}
              />
            </Dashboard>
          ))}
          <Dashboard aria-label="News">
            <Announcement
              className="col-span-full"
              quiet
              eyebrow="Pre-release, running now"
              title="Kaeso 3.1.0-rc.2"
              actions={
                <Button size="sm" variant="secondary">
                  Read what's new
                </Button>
              }
              onDismiss={() => {}}
            />
          </Dashboard>
        </div>
      </StateSection>
      <StateSection title="About: the name, then the version this install runs, as a stable release and a pre-release">
        <div className="grid w-full gap-48 sm:grid-cols-2">
          <AboutHeader
            tagline="The open-source AI gateway you run yourself"
            versionLabel="Version"
            version="3.1.0"
            meta="Published 2 Dec 2026"
            actions={<Button>What's new in Kaeso</Button>}
          />
          <AboutHeader
            tagline="The open-source AI gateway you run yourself"
            versionLabel="Version"
            version="3.1.0-rc.2"
            badge={<Badge>Pre-release</Badge>}
            meta="Published 28 Nov 2026"
            actions={<Button>What's new in Kaeso</Button>}
          />
        </div>
      </StateSection>
      <StateSection title="Changes written as text">
        <div className="flex gap-16">
          <Delta value={0.17} />
          <Delta value={-0.04} />
          <Delta value={0.18} better="none" />
          <Delta value={0.23} better="down" />
          <Delta value={0} />
        </div>
      </StateSection>
    </>
  );
}
