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
  ModelLabel,
  RankList,
  Readout,
  SettingsPanel,
  Sparkline,
  Status,
  TextAction,
  TimeseriesChart,
  VersionHead,
  icons,
} from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Dashboard",
  description: "Shows at a glance how things stand: the figures of a period, the chart behind each and what used the most.",
  group: "Charts and numbers",
  entry: "dashboard",
  import: "Dashboard, DashboardCell, CellHeader, CellInset, MetricTabs, Readout, Delta, RollingNumber, RankList, Legend",
  a11y: [
    "The figures over a chart are tabs: one stop, arrow keys, Home and End choose, and the chosen one says which chart it drives.",
    "A change says “better” or “worse” to screen readers where its color does.",
  ],
  instead: [
    { when: "Many rows to compare, sort and filter by column", use: "data-table" },
    { when: "One list of who or what used the most", use: "rank-list" },
    { when: "One chart with a heading of its own", use: "timeseries-chart" },
    { when: "How much of a budget or limit is used", use: "meter" },
  ],
};
export const examples = [{ id: "overview", title: "A project's overview", fn: "Overview" }];

const START = Date.UTC(2026, 9, 9);
const NOW = [
  1840, 1910, 2120, 1610, 1730, 1980, 1820, 1860, 1880, 1930, 1870, 1850, 1900, 4170, 1950, 2090, 2080, 2060, 2010, 1990, 1970, 1960, 2200, 2050, 1880, 1990,
  2010, 2060, 2030, 1460,
];
const earlier = (v: number, i: number) => v * (0.82 + ((i * 37) % 12) / 100);
const COURSE: Record<string, number[]> = {
  requests: NOW,
  tokens: NOW.map((v, i) => v * (2200 + ((i * 53) % 300))),
  cost: NOW.map((v, i) => (v * (100 + ((i * 29) % 14))) / 100_000),
  errors: NOW.map((v, i) => Math.round((v * (4 + ((i * 17) % 7))) / 1000)),
};
const SPENT = [1.9, 3.8, 5.8, 7.9, 9.7, 11.8, 13.39];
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
    label: "Failed requests",
    value: "416",
    change: { value: 0.23, better: "down" as const },
    detail: "vs. prior 30 days",
  },
];

// Under a name of its own a figure needs no note on what its change compares: the legend beside the chart says it.
const FIGURES = TABS.map(({ detail: _detail, ...tab }) => tab);
const LABELS: Record<string, string> = Object.fromEntries(TABS.map((tab) => [tab.id, tab.label]));
const COLORS: Record<string, string> = Object.fromEntries(TABS.map((tab) => [tab.id, tab.trendColor]));

const model = (provider: string, providerName: string, id: string, name?: string) => (
  <ModelLabel className="min-w-0" provider={provider} providerName={providerName} model={id} {...(name ? { name } : {})} />
);
const MODELS = [
  {
    id: "haiku",
    label: model("anthropic", "Anthropic", "claude-haiku-5-5", "Claude Haiku 5.5"),
    value: "31,629",
    secondary: "53%",
    share: 0.53,
    change: { value: 0.21, better: "none" as const },
  },
  {
    id: "embed",
    label: model("openai", "OpenAI", "text-embedding-3-small"),
    value: "13,043",
    secondary: "22%",
    share: 0.22,
    change: { value: -0.04, better: "none" as const },
  },
  {
    id: "sonnet",
    label: model("anthropic", "Anthropic", "claude-sonnet-5-6", "Claude Sonnet 5.6"),
    value: "8,007",
    secondary: "13%",
    share: 0.13,
    change: { value: 0.36, better: "none" as const },
  },
  { id: "mini", label: model("openai", "OpenAI", "gpt-5.4-mini", "GPT-5.4 mini"), value: "4,655", secondary: "8%", share: 0.08, change: "New" },
];
const SHARES = MODELS.slice(0, 3).map(({ id, label, value, share }) => ({ id, label, value, share }));

export function Overview() {
  const [metric, setMetric] = useState("requests");
  const [view, setView] = useState<"chart" | "table">("chart");
  return (
    <div className="w-full">
      <Dashboard aria-label="Usage in the period" columns={2} surface="cards" headingLevel={2}>
        <DashboardCell
          className="col-span-full"
          lead={<MetricTabs figures aria-label="Metric to chart" items={FIGURES} value={metric} onValueChange={setMetric} controls="dashboard-chart" />}
          title="Per day, UTC"
          actions={
            <>
              <Legend items={[{ id: "before", label: "Previous 30 days", color: "var(--k-text-tertiary)", dashed: true }]} />
              <Button
                size="sm"
                variant="quiet"
                icon={view === "chart" ? icons.list : icons.chart}
                aria-label={view === "chart" ? "View as table" : "View as chart"}
                onClick={() => setView(view === "chart" ? "table" : "chart")}
              />
            </>
          }
        >
          <CellInset grow>
            <div id="dashboard-chart" className="mt-8">
              <TimeseriesChart
                aria-label={LABELS[metric] ?? ""}
                kind="area"
                hideLegend
                shares={false}
                view={view}
                height={200}
                timeZone="UTC"
                series={[
                  { id: "now", label: "This period", color: COLORS[metric] ?? "var(--k-viz-1)", points: points(COURSE[metric] ?? NOW) },
                  {
                    id: "before",
                    label: "Previous 30 days",
                    color: "var(--k-text-tertiary)",
                    dashed: true,
                    points: points((COURSE[metric] ?? NOW).map(earlier)),
                  },
                ]}
              />
            </div>
          </CellInset>
        </DashboardCell>
        <DashboardCell className="@dashboard-2:col-span-1" title="November spend" href="#spend">
          <Readout value="$13.39" detail="On pace for $60.45" />
          <CellInset grow>
            <div className="mt-auto pt-12">
              <Sparkline
                fluid
                height={96}
                fromZero
                partial={{ ongoing: true }}
                color="var(--k-viz-3)"
                aria-label="Spend so far in November, day by day"
                values={SPENT}
              />
            </div>
          </CellInset>
        </DashboardCell>
        <DashboardCell
          className="@dashboard-2:col-span-1"
          title="Models by requests"
          actions={
            <Button size="sm" variant="quiet">
              All 7
            </Button>
          }
        >
          <RankList aria-label="Models by requests" items={MODELS.map((m) => ({ ...m, href: `#${m.id}` }))} />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}

export const kinds = [
  { name: "A figure and its course", says: "for one number that matters by itself", fn: "OneFigure" },
  { name: "A ranking", says: "for who or what used the most", fn: "Ranking" },
  { name: "Several figures", says: "on one surface, to be read together", fn: "SeveralFigures", wide: true },
  { name: "A piece of news", says: "across the top of a home page, until someone closes it", fn: "News", wide: true },
];
export const conditions = [
  { name: "Loading", fn: "Loading" },
  { name: "The next period on its way", fn: "Refreshing" },
  { name: "Nothing in the period", fn: "Nothing" },
  { name: "Couldn't load", fn: "Failed" },
  { name: "Little room", fn: "LittleRoom" },
  { name: "Too long", fn: "TooLong" },
];
export function OneFigure() {
  return (
    <div className="w-full">
      <Dashboard aria-label="Spend" surface="cards" headingLevel={3}>
        <DashboardCell title="November spend" href="#spend">
          <div className="flex items-end justify-between">
            <Readout value="$13.39" detail="On pace for $60.45" />
            <div className="w-2/5 min-w-0">
              <CellInset>
                <Sparkline
                  fluid
                  height={48}
                  fromZero
                  partial={{ ongoing: true }}
                  color="var(--k-viz-3)"
                  aria-label="Spend so far in November, day by day"
                  values={SPENT}
                />
              </CellInset>
            </div>
          </div>
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function Ranking() {
  return (
    <div className="w-full">
      <Dashboard aria-label="Models" surface="cards" headingLevel={3}>
        <DashboardCell title="Models by requests">
          <RankList aria-label="Models by requests" items={SHARES} />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function SeveralFigures() {
  return (
    <div className="w-full">
      <Dashboard aria-label="Requests in the period" columns={2} wideColumns={4} headingLevel={3}>
        <DashboardCell title="Requests">
          <Readout value="59,415" change={{ value: 0.17, better: "none" }} detail="1,980 a day" />
        </DashboardCell>
        <DashboardCell title="Median latency">
          <Readout value="1.2" unit="seconds" change={{ value: -0.08, better: "down" }} detail="0.4 s to the first token" />
        </DashboardCell>
        <DashboardCell title="Cache hit">
          <Readout value="48%" change={{ value: 0.05, unit: "points" }} detail="62.6M tokens from cache" />
        </DashboardCell>
        <DashboardCell title="Error rate">
          <Readout value="0.7%" change={{ value: 0.0028, unit: "points", better: "down" }} detail="416 failed" />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function News() {
  return (
    <div className="w-full">
      <Dashboard aria-label="News">
        <Announcement
          className="col-span-full"
          quiet
          eyebrow="Running now"
          title="Kaeso 3.1.0"
          actions={
            <Button size="sm" variant="secondary">
              What's new
            </Button>
          }
          onDismiss={() => {}}
        />
      </Dashboard>
    </div>
  );
}
export function Loading() {
  return (
    <div className="w-full">
      <Dashboard aria-label="Spend" surface="cards" headingLevel={3}>
        <DashboardCell title="November spend">
          <Readout value="" loading />
        </DashboardCell>
        <DashboardCell title="Models by requests">
          <RankList aria-label="Models by requests" items={[]} loading rows={3} />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function Refreshing() {
  return (
    <div className="w-full">
      <Dashboard aria-label="Spend" surface="cards" headingLevel={3} busy>
        <DashboardCell title="November spend">
          <Readout value="$13.39" detail="On pace for $60.45" />
        </DashboardCell>
        <DashboardCell title="Models by requests">
          <RankList aria-label="Models by requests" items={SHARES} />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function Nothing() {
  return (
    <div className="w-full">
      <Dashboard aria-label="Spend" surface="cards" headingLevel={3}>
        <DashboardCell title="November spend">
          <Readout value="$0.00" detail="No requests in this period" />
        </DashboardCell>
        <DashboardCell title="Models by requests">
          <RankList aria-label="Models by requests" items={[]} rows={3} empty="Nothing in this period" />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function LittleRoom() {
  return (
    <div className="w-full">
      <Dashboard aria-label="Usage in the period" surface="cards" headingLevel={3}>
        <DashboardCell lead={<Figures />} />
      </Dashboard>
    </div>
  );
}
export function TooLong() {
  return (
    <div className="w-full">
      <Dashboard aria-label="Keys" surface="cards" headingLevel={3}>
        <DashboardCell title="API keys by failed requests in the period">
          <RankList
            aria-label="API keys by failed requests"
            items={[
              {
                id: "long",
                label: <span className="min-w-0 truncate">checkout-worker-for-the-nightly-batch-in-europe</span>,
                value: "1,284,503",
                share: 0.9,
              },
              { id: "short", label: <span className="min-w-0 truncate">checkout-web</span>, value: "12", share: 0.01 },
            ]}
          />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function Failed() {
  return (
    <div className="w-full">
      <Dashboard aria-label="Spend" surface="cards" headingLevel={3}>
        <DashboardCell title="November spend">
          <Readout value="—" detail="Couldn't load" />
        </DashboardCell>
        <DashboardCell title="Models by requests">
          <RankList aria-label="Models by requests" items={[]} rows={3} error="Couldn't load the models" onRetry={() => {}} />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}

function Figures({ count = TABS.length, loading }: { count?: number; loading?: boolean }) {
  const [metric, setMetric] = useState("requests");
  return <MetricTabs figures aria-label="Metric to chart" items={FIGURES.slice(0, count)} value={metric} onValueChange={setMetric} loading={loading} />;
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
      <StateSection title="A version: the one that runs, on the page itself, and the step to a release that is out, in a panel">
        <div className="flex w-full max-w-settings flex-col gap-32">
          <VersionHead version="3.1.0" place="page" actions={<Button size="sm">Release notes</Button>}>
            <Status tone="success" icon={icons.success}>
              Up to date
            </Status>
            <span aria-hidden>·</span>
            <span>Checked 2 min ago</span>
            <span aria-hidden>·</span>
            <TextAction>Check now</TextAction>
          </VersionHead>
          <SettingsPanel aria-label="Version" foot={<span>Installs by itself tonight at 03:00</span>}>
            <VersionHead version="3.1.0" from="3.0.4" label="3.0.4 to 3.1.0" actions={<Button leadingIcon={icons.update}>Update now</Button>}>
              Out since today, 08:37
            </VersionHead>
          </SettingsPanel>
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
