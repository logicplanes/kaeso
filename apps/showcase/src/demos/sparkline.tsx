import { CellInset, Dashboard, DashboardCell, List, Readout, Sparkline, Text } from "@logicplanes/kaeso-ui";
import { dateFormatter } from "@logicplanes/kaeso-ui/format";
import { useFormatters, useLocale } from "@logicplanes/kaeso-ui/i18n";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Sparkline",
  description: "Shows how a figure came about, small enough to stand beside it: the last two weeks of a key, the month's spend so far.",
  group: "Charts and numbers",
  entry: "charts",
  import: "Sparkline",
  keyboard: [
    ["Tab", "Moves to a line that can be read day by day, and shows its newest day"],
    ["← →", "Moves a day at a time"],
    ["Home End", "Jumps to the first or the newest day"],
    ["Escape", "Hides the day"],
  ],
  a11y: [
    "The line is one image with a name, so say in it what it shows and over which time.",
    "With `labels` the day under the pointer, the finger or the arrow keys is announced with its value.",
    "It has no scale: the figure it belongs to always stands beside it.",
  ],
  instead: [
    { when: "Something to read values and dates from", use: "timeseries-chart" },
    { when: "Separate amounts, held against each other", use: "bar-chart" },
    { when: "How much of a budget or limit is used", use: "meter" },
  ],
};
export const examples = [{ id: "keys", title: "Keys and what they did", fn: "Keys" }];

const SO_FAR = { ongoing: true } as const;
const WEB = [1480, 1450, 2960, 1490, 1510, 1620, 1530, 1500, 1470, 1490, 1520, 1560, 1640, 610];
const WORKER = [690, 650, 640, 610, 660, 700, 590, 600, 640, 690, 660, 620, 710, 240];
const CI = [38, 46, 31, 30, 0, 0, 44, 41, 29, 52, 61, 0, 0, 22];
const SPENT = [5.8, 11.9, 18.2, 23.1, 27.4, 35.2, 42.9, 48.8, 54.1, 59.7, 67.3, 75.8, 82.4, 86.1];
const HIT = [0.61, 0.62, 0.58, 0.6, 0.41, 0.22, 0.57, 0.59, 0.6, 0.58, 0.61, 0.52, 0.19, 0.63];

const KEYS = [
  { id: "web", name: "checkout-web", values: WEB },
  { id: "worker", name: "checkout-worker", values: WORKER },
  { id: "ci", name: "ci-smoke-tests", values: CI },
  { id: "staging", name: "staging", values: CI.map(() => 0) },
];
const total = (values: number[]) => values.reduce((sum, v) => sum + v, 0);

export function Keys() {
  const { formatNumber } = useFormatters();
  return (
    <div className="w-full max-w-480">
      <List
        aria-label="Keys"
        items={KEYS.map(({ id, name, values }) => ({
          id,
          textValue: name,
          title: name,
          meta: (
            <span className="grid grid-flow-col items-center gap-16">
              <span className="flex w-96 items-center">
                <Sparkline fluid height={24} fromZero partial={SO_FAR} values={values} aria-label={`${name}: requests per day, the last 14 days`} />
              </span>
              <span className="flex w-56 justify-end">
                <Text tabular>{formatNumber(total(values))}</Text>
              </span>
            </span>
          ),
        }))}
      />
    </div>
  );
}

export const kinds = [
  { name: "In a row", says: "beside a name and its figure", fn: "InARow" },
  { name: "With a fill", says: "where it has more height, as beside a large figure", fn: "WithAFill" },
  { name: "Day by day", says: "for values one can point at, and reach with the arrow keys", fn: "DayByDay", wide: true },
];
export const conditions = [
  { name: "Today still counting", fn: "StillCounting" },
  { name: "Never used", fn: "NeverUsed" },
  { name: "The first day", fn: "FirstDay" },
  { name: "Days without a value", fn: "Gaps" },
  { name: "Always the same", fn: "Same" },
  { name: "Below zero", fn: "BelowZero" },
];
export function InARow() {
  const { formatNumber } = useFormatters();
  return (
    <div className="flex items-center gap-12">
      <Text mono variant="small">
        gpt-6.2-sol
      </Text>
      <Sparkline aria-label="Requests per day, the last 14 days" fromZero partial={SO_FAR} values={WORKER} />
      <Text tabular>{formatNumber(total(WORKER))}</Text>
    </div>
  );
}
export function WithAFill() {
  const { formatPercent } = useFormatters();
  return (
    <div className="flex w-280 max-w-full items-end justify-between gap-16">
      <div className="-mx-12">
        <Readout value={formatPercent(0.58, 0)} detail="read from cache" />
      </div>
      <div className="w-120">
        <Sparkline fluid height={48} fromZero partial={SO_FAR} color="var(--k-viz-6)" aria-label="Cache hit per day, the last 14 days" values={HIT} />
      </div>
    </div>
  );
}
function useDays(count: number) {
  const day = dateFormatter({ day: "numeric", month: "short", timeZone: "UTC" }, useLocale());
  return Array.from({ length: count }, (_, i) => day(new Date(Date.UTC(2026, 11, 14 - count + 1 + i))));
}
function useDollars() {
  const { formatNumber } = useFormatters();
  return (v: number) => formatNumber(v, { style: "currency", currency: "USD" });
}
export function DayByDay() {
  const dollars = useDollars();
  const days = useDays(SPENT.length);
  return (
    <div className="w-full max-w-480">
      <Dashboard aria-label="Spend" surface="cards" headingLevel={3}>
        <DashboardCell title="December spend">
          <Readout value={dollars(SPENT.at(-1)!)} detail="so far" />
          <CellInset>
            <div className="mt-12">
              <Sparkline
                fluid
                height={64}
                fromZero
                partial={SO_FAR}
                color="var(--k-viz-3)"
                values={SPENT}
                labels={days}
                formatValue={dollars}
                aria-label="Spend so far in December, day by day"
              />
            </div>
          </CellInset>
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function StillCounting() {
  return <Sparkline aria-label="Requests per day, today still counting" fromZero partial={SO_FAR} values={WEB} />;
}
export function NeverUsed() {
  return <Sparkline aria-label="No requests in 14 days" values={CI.map(() => 0)} />;
}
export function FirstDay() {
  return <Sparkline aria-label="Requests on the first day" values={[12]} />;
}
export function Gaps() {
  return <Sparkline aria-label="Error rate per day" fromZero values={[0.02, 0.03, 0.02, NaN, NaN, 0.01, 0.02, 0.05, 0.03, NaN, 0.02, 0.01]} />;
}
export function Same() {
  return <Sparkline aria-label="The same every day" values={[5, 5, 5, 5, 5]} />;
}
export function BelowZero() {
  return <Sparkline aria-label="Change against the day before" values={[-2, 1, -1, 3, 2, -3, 4]} />;
}

export function States() {
  return (
    <>
      <StateSection title="In a row">
        <div className="flex flex-col gap-12">
          <StillCounting />
          <NeverUsed />
          <FirstDay />
          <Gaps />
          <Same />
          <BelowZero />
          <Sparkline aria-label="No values" values={[]} />
          <Sparkline aria-label="A year, day by day" fromZero values={Array.from({ length: 365 }, (_, i) => 40 + ((i * 37) % 23) + i / 9)} />
        </div>
      </StateSection>
      <StateSection title="With a fill">
        <div className="flex w-320 max-w-full flex-col gap-24">
          <Sparkline fluid height={48} fromZero partial={SO_FAR} aria-label="Requests per day" values={WEB} />
          <Sparkline fluid height={48} aria-label="One value, with a fill" values={[5]} />
          <Sparkline fluid height={48} aria-label="No values, with a fill" values={[]} />
          <Sparkline fluid height={48} fromZero color="var(--k-viz-4)" aria-label="Error rate, with gaps" values={[0.02, 0.03, NaN, 0.01, 0.05, 0.02]} />
        </div>
      </StateSection>
      <StateSection title="Day by day">
        <DayByDay />
      </StateSection>
    </>
  );
}
